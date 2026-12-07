// SPDX-FileCopyrightText: 2024 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Logged-in user feature

use std::sync::{Arc, atomic::AtomicI64};

pub(crate) use aircommon::identifiers::UsernameHash;
use aircommon::identifiers::{UserId, Username};
use aircoreclient::clients::StorageObjectType;
use aircoreclient::{
    AccountDeletionStatus, Asset, ChatId, ContactType, PartialContact, UnlinkReason,
    clients::CoreUser, db::notification::DbEntityId,
};
use anyhow::ensure;
use chrono::{DateTime, Utc};
use flutter_rust_bridge::frb;
use qs::QueueContext;
use tokio::sync::{Notify, watch};
use tokio_stream::StreamExt;
use tokio_util::sync::CancellationToken;
use tracing::{debug, error};
use url::Url;
use username::{UsernameBackgroundTasks, UsernameContext};

use crate::api::logging::tar_logs;
use crate::api::multi_device::linking_code_from_url;
use crate::api::qr_code::{LumaFrame, decode_qr_code};
use crate::api::types::UiContact;
use crate::{
    StreamSink,
    notifications::NotificationService,
    util::{Cubit, CubitCore, spawn_from_sync},
};

use super::{
    notification_context::{NotificationContextBase, NotificationPolicy},
    notifications::NotificationContent,
    types::{UiUserId, UiUsername},
    user::User,
};

mod qs;
mod username;

const DELETE_ACCOUNT_CONFIRMATION_TEXT: &str = "delete";

/// State of the [`UserCubit`] which is the logged in user
///
/// Opaque, cheaply cloneable, copy-on-write type
///
/// Note: This has a prefix `Ui` to avoid conflicts with the `User`.
//
// TODO: Currently, frb does not support exposing eq and hash to Dart. When it is possible, we
// should do it, to minimize the amount of UI rebuilds in Flutter.
//
// See:
// * <https://github.com/phnx-im/air/issues/247>
// * <https://github.com/fzyzcjy/flutter_rust_bridge/issues/2238>
#[frb(opaque)]
#[derive(Debug, Clone)]
pub struct UiUser {
    inner: Arc<UiUserInner>,
}

#[frb(ignore)]
#[derive(Debug, Clone)]
struct UiUserInner {
    user_id: UserId,
    usernames: Vec<Username>,
    /// Status of the version of the client communicated by the server.
    version_status: VersionStatus,
    /// Why this device must reset itself, if it must.
    unlink_reason: Option<UiUnlinkReason>,
    /// Whether the account deletion was aborted and the user wasn't told yet.
    account_deletion_aborted: bool,
    /// The maximum number of devices that can be linked.
    ///
    /// Communicated by the server at connection establishment. 0 means unlimited.
    max_devices: u32,
}

#[derive(Debug, Clone, Copy)]
#[frb(dart_metadata = ("freezed"))]
pub enum VersionStatus {
    /// No expiration is announced by the server.
    Supported,
    /// Server rejects this version.
    Unsupported,
    /// The server announced that the version stops being accepted at this time.
    ExpiresAt(DateTime<Utc>),
}

/// Why this device must reset itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UiUnlinkReason {
    /// Another device of this user removed this one from the self group.
    Unlinked,
    /// The account is deleted, by this or another device of this user.
    AccountDeleted,
}

impl From<UnlinkReason> for UiUnlinkReason {
    fn from(reason: UnlinkReason) -> Self {
        match reason {
            UnlinkReason::Unlinked => Self::Unlinked,
            UnlinkReason::AccountDeleted => Self::AccountDeleted,
        }
    }
}

/// Whether the account deletion finished.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UiAccountDeletionStatus {
    /// The account is deleted.
    Completed,
    /// The deletion continues in the background, also after a restart.
    Pending,
}

impl From<AccountDeletionStatus> for UiAccountDeletionStatus {
    fn from(status: AccountDeletionStatus) -> Self {
        match status {
            AccountDeletionStatus::Completed => Self::Completed,
            AccountDeletionStatus::Pending => Self::Pending,
        }
    }
}

impl UiUser {
    fn new(inner: Arc<UiUserInner>) -> Self {
        Self { inner }
    }

    /// Loads state in the background
    fn spawn_load(state_tx: watch::Sender<UiUser>, core_user: CoreUser) {
        spawn_from_sync(async move {
            // The state is durable, so a device that was unlinked, or whose
            // account deletion was aborted, while it was not running still
            // reports it on the next launch.
            Self::reload_account_state(&state_tx, &core_user).await;

            // Load the max_devices from local storage.
            match core_user.max_devices().await {
                Ok(max_devices) => {
                    state_tx.send_if_modified(|state| {
                        if state.inner.max_devices == max_devices {
                            return false;
                        }
                        Arc::make_mut(&mut state.inner).max_devices = max_devices;
                        true
                    });
                }
                Err(error) => {
                    error!(%error, "failed to load max_devices");
                }
            }
        });
    }

    /// Re-reads the unlink reason and whether an account deletion was
    /// aborted, and emits them if they changed.
    #[frb(ignore)]
    async fn reload_account_state(state_tx: &watch::Sender<UiUser>, core_user: &CoreUser) {
        match core_user.has_unreported_account_deletion_abort().await {
            Ok(aborted) => {
                state_tx.send_if_modified(|state| {
                    if state.inner.account_deletion_aborted == aborted {
                        return false;
                    }
                    Arc::make_mut(&mut state.inner).account_deletion_aborted = aborted;
                    true
                });
            }
            Err(error) => error!(%error, "failed to read whether the account deletion was aborted"),
        }
        match core_user.account_unlink_reason().await {
            Ok(reason) => {
                let reason = reason.map(UiUnlinkReason::from);
                state_tx.send_if_modified(|state| {
                    if state.inner.unlink_reason == reason {
                        return false;
                    }
                    let inner = Arc::make_mut(&mut state.inner);
                    inner.unlink_reason = reason;
                    true
                });
            }
            Err(error) => error!(%error, "failed to read the unlink reason"),
        }
    }

    #[frb(getter, sync)]
    pub fn user_id(&self) -> UiUserId {
        self.inner.user_id.clone().into()
    }

    #[frb(getter, sync)]
    pub fn usernames(&self) -> Vec<UiUsername> {
        self.inner
            .usernames
            .iter()
            .cloned()
            .map(From::from)
            .collect()
    }

    /// Return the status of the client version communicated by the server.
    #[frb(getter, sync)]
    pub fn version_status(&self) -> VersionStatus {
        self.inner.version_status
    }

    /// Why this device must reset itself, if it must.
    #[frb(getter, sync)]
    pub fn unlink_reason(&self) -> Option<UiUnlinkReason> {
        self.inner.unlink_reason
    }

    /// Whether the account deletion was aborted and the user wasn't told yet,
    /// for example because it aborted in the background. See
    /// [`UserCubitBase::account_deletion_abort_reported`].
    #[frb(getter, sync)]
    pub fn account_deletion_aborted(&self) -> bool {
        self.inner.account_deletion_aborted
    }

    #[frb(getter, sync)]
    pub fn max_devices(&self) -> u32 {
        self.inner.max_devices
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppState {
    MobileBackground,
    /// In the mobile background, but still listening to the queue with server
    /// keep-alives, for devices without push notifications
    MobileBackgroundListening,
    DesktopBackground,
    Foreground,
}

/// Provides access to the logged in user and their profile.
///
/// Also listens to queue service messages and fetches updates from the server. The lifetime of the
/// listening stream is tied to the lifetime of the cubit.
///
/// This cubit should not be created more than once, because the logged in user exists in the
/// system only once.
///
/// Allows other cubits to listen to the messages fetched from the server. In this regard, it is
/// special because it is a construction entry point of other cubits.
#[frb(opaque)]
pub struct UserCubitBase {
    core: CubitCore<UiUser>,
    context: CubitContext,
    app_state_tx: watch::Sender<AppState>,
    /// Held for its drop guards. They stop the listeners with the cubit.
    _background_listen_username_tasks: UsernameBackgroundTasks,
    cancel: CancellationToken,
}

impl UserCubitBase {
    #[frb(sync)]
    pub fn new(user: &User, notification_context: &NotificationContextBase) -> Self {
        let core_user = user.user.clone();

        let core = CubitCore::with_initial_state(UiUser::new(Arc::new(UiUserInner {
            user_id: user.user.user_id().clone(),
            usernames: Vec::new(),
            version_status: VersionStatus::Supported,
            unlink_reason: None,
            account_deletion_aborted: false,
            max_devices: 0,
        })));

        UiUser::spawn_load(core.state_tx().clone(), core_user.clone());

        let notification_service = notification_context.notification_service.clone();
        let notification_policy = notification_context.subscribe();

        let (app_state_tx, app_state) = watch::channel(AppState::Foreground);

        let cancel = CancellationToken::new();

        let context = CubitContext {
            state_tx: core.state_tx().clone(),
            core_user,
            app_state,
            notification_policy,
            notification_service,
            queue_restart: Default::default(),
            queue_last_event_at: Default::default(),
        };

        // emit persisted store notifications
        context.spawn_emit_stored_notifications(cancel.clone());

        // react to an unlink reason or an aborted account deletion recorded in
        // the background
        context.spawn_reload_account_state(cancel.clone());

        // start background task listening for incoming messages
        QueueContext::new(context.clone())
            .into_task(cancel.clone())
            .spawn();

        // start background tasks listening for incoming username messages
        let background_listen_username_tasks =
            UsernameContext::spawn_sync(context.clone(), cancel.clone());

        Self {
            core,
            context,
            app_state_tx,
            _background_listen_username_tasks: background_listen_username_tasks,
            cancel: cancel.clone(),
        }
    }

    #[frb(ignore)]
    pub(crate) fn core_user(&self) -> &CoreUser {
        &self.context.core_user
    }

    #[frb(ignore)]
    pub(crate) fn notification_service(&self) -> &NotificationService {
        &self.context.notification_service
    }

    // Cubit interface

    #[frb(getter, sync)]
    pub fn is_closed(&self) -> bool {
        self.core.is_closed()
    }

    pub fn close(&self) {
        self.core.close();
        self.cancel.cancel();
    }

    #[frb(getter, sync)]
    pub fn state(&self) -> UiUser {
        self.core.state()
    }

    pub async fn stream(&self, sink: StreamSink<UiUser>) {
        self.core.stream(sink).await;
    }

    /// Emits the app badge count with an initial value and for subsequent
    /// changes.
    #[frb(type_64bit_int)]
    pub async fn badge_count_stream(&self, sink: StreamSink<usize>) {
        let counts = self
            .context
            .core_user
            .watch_badge_count(|count| sink.add(count));
        // Fails only once the Dart side cancelled the stream.
        let _cancelled = self.cancel.run_until_cancelled(counts).await;
    }

    // Cubit methods

    /// Decodes the QR codes in a camera frame and returns a linking code.
    ///
    /// Returns `None` if no readable QR code in the frame holds a multi-device
    /// linking URL for this user's home server.
    pub fn decode_multi_device_linking_qr(
        &self,
        frame: LumaFrame,
    ) -> anyhow::Result<Option<String>> {
        let domain = self.core_user().user_id().domain();
        decode_qr_code(&frame, |text| linking_code_from_url(domain, text))
    }

    /// Set the display name and/or profile picture of the user.
    pub async fn set_profile(
        &self,
        display_name: Option<String>,
        profile_picture: Option<Vec<u8>>,
    ) -> anyhow::Result<()> {
        let display_name = display_name.map(|s| s.parse()).transpose()?;
        let profile_picture = profile_picture.map(Asset::Value);

        let mut profile = self.context.core_user.own_user_profile().await?;
        if let Some(value) = display_name {
            profile.display_name = value;
        }
        if let Some(value) = profile_picture {
            profile.profile_picture = Some(value);
        }
        self.context.core_user.set_own_user_profile(profile).await?;

        Ok(())
    }

    /// Adds multiple users to the chat with the given [`ChatId`].
    ///
    /// Users that cannot be added because their client is not compatible
    /// with the group are left out of the invite and returned.
    #[frb(positional)]
    pub async fn add_users_to_chat(
        &self,
        chat_id: ChatId,
        user_ids: Vec<UiUserId>,
    ) -> anyhow::Result<Vec<UiUserId>> {
        let user_ids: Vec<_> = user_ids.into_iter().map(From::from).collect();
        let result = self
            .context
            .core_user
            .invite_users(chat_id, &user_ids)
            .await?;
        Ok(result.users_not_added.into_iter().map(From::from).collect())
    }

    #[frb(positional)]
    pub async fn remove_user_from_chat(
        &self,
        chat_id: ChatId,
        user_id: UiUserId,
    ) -> anyhow::Result<()> {
        self.context
            .core_user
            .remove_users(chat_id, vec![user_id.into()])
            .await?;
        Ok(())
    }

    /// Deletes the chat on the server and erases it on all of the user's
    /// devices. Fails without a change if the server cannot be reached.
    #[frb(positional)]
    pub async fn delete_chat(&self, chat_id: ChatId) -> anyhow::Result<()> {
        self.context.core_user.delete_and_erase_chat(chat_id).await
    }

    /// Retracts the outgoing contact request of the chat, so its recipient can
    /// no longer accept it, and erases the chat.
    #[frb(positional)]
    pub async fn retract_contact_request(&self, chat_id: ChatId) -> anyhow::Result<()> {
        self.context
            .core_user
            .retract_contact_request(chat_id)
            .await
    }

    /// Declines the incoming contact requests of the chat and erases the chat.
    /// Their sender is not told.
    #[frb(positional)]
    pub async fn decline_contact_request(&self, chat_id: ChatId) -> anyhow::Result<()> {
        self.context
            .core_user
            .decline_contact_request(chat_id)
            .await
    }

    /// Only delete the local chat data, do not delete the chat on the server or try to leave it.
    ///
    /// Used for development purposes.
    #[frb(positional)]
    pub async fn dev_erase_chat(&self, chat_id: ChatId) -> anyhow::Result<()> {
        self.context.core_user.erase_chat(chat_id).await?;
        Ok(())
    }

    #[frb(positional)]
    pub async fn leave_chat(&self, chat_id: ChatId) -> anyhow::Result<()> {
        self.context.core_user.leave_chat(chat_id).await
    }

    #[frb(getter)]
    pub async fn contacts(&self) -> anyhow::Result<Vec<UiContact>> {
        let contacts = self
            .context
            .core_user
            .contacts_with_supported_features()
            .await?;
        Ok(contacts.into_iter().map(From::from).collect())
    }

    pub async fn contact(&self, user_id: UiUserId) -> anyhow::Result<Option<UiContact>> {
        let Some(contact) = self.context.core_user.contact_type(&user_id.into()).await? else {
            return Ok(None);
        };
        match contact {
            ContactType::Full(contact) => Ok(Some(contact.into())),
            ContactType::Partial(PartialContact::TargetedMessage(contact)) => {
                Ok(Some(contact.into()))
            }
            ContactType::Partial(PartialContact::Username(_)) => Ok(None),
        }
    }

    pub async fn addable_contacts(&self, chat_id: ChatId) -> anyhow::Result<Vec<UiContact>> {
        let Some(members) = self.context.core_user.chat_participants(chat_id).await else {
            return Ok(vec![]);
        };
        let mut contacts = self.contacts().await.unwrap_or_default();
        // Retain only those contacts that are not already in the chat
        contacts.retain(|contact| {
            !members
                .iter()
                .any(|member| member.uuid() == contact.user_id.uuid)
        });
        Ok(contacts)
    }

    pub fn set_app_state(&self, _app_state: AppState) {
        let app_state = _app_state;
        debug!(?app_state, "app state changed");
        let _no_receivers = self.app_state_tx.send(app_state);
    }

    /// Reconnects the queue stream, e.g. after a network change.
    pub fn reconnect_queue(&self) {
        self.context.queue_restart.notify_waiters();
    }

    /// Reconnects the queue stream if it went silent, and fetches the username
    /// messages when listening in the background.
    pub async fn on_background_wake(&self) {
        if !self.context.reconnect_queue_if_silent() {
            return;
        }
        // On a blocking thread, since the future is not `Send`
        let core_user = self.context.core_user.clone();
        let runtime = tokio::runtime::Handle::current();
        let fetched = tokio::task::spawn_blocking(move || {
            runtime.block_on(core_user.fetch_and_process_username_messages())
        })
        .await;
        let stored_requests = match fetched {
            Ok(Ok(stored_requests)) => stored_requests,
            Ok(Err(error)) => {
                error!(%error, "failed to fetch username messages");
                return;
            }
            Err(error) => {
                error!(%error, "username messages fetch panicked");
                return;
            }
        };
        let user = User::from_core_user(self.context.core_user.clone());
        let mut notifications = Vec::with_capacity(stored_requests.len());
        let chat_ids: Vec<_> = stored_requests
            .iter()
            .map(|stored| stored.chat_id)
            .collect();
        user.new_connection_request_notifications(&chat_ids, &mut notifications)
            .await;
        self.context.show_notifications(notifications).await;
        let moved_from: Vec<_> = stored_requests
            .into_iter()
            .filter_map(|stored| stored.moved_from)
            .collect();
        if !moved_from.is_empty() {
            self.context
                .notification_service
                .cancel_chat_notifications(moved_from)
                .await;
        }
    }

    /// Registers a new username.
    ///
    /// Returns `false` if the username is taken.
    /// [`UsernameContext::spawn_sync`] updates the UI state and the listener.
    pub async fn add_username(&self, username: UiUsername) -> anyhow::Result<bool> {
        let username = Username::new(username.plaintext)?;
        let added = self.context.core_user.add_username(username).await?;
        Ok(added.is_some())
    }

    pub async fn remove_username(&self, username: UiUsername) -> anyhow::Result<()> {
        let username = Username::new(username.plaintext)?;
        self.context.core_user.remove_username(&username).await?;
        Ok(())
    }

    pub async fn report_spam(&self, spammer_id: UiUserId) -> anyhow::Result<()> {
        self.context.core_user.report_spam(spammer_id.into()).await
    }

    pub async fn block_contact(&self, user_id: UiUserId) -> anyhow::Result<()> {
        self.context.core_user.block_contact(user_id.into()).await
    }

    pub async fn unblock_contact(&self, user_id: UiUserId) -> anyhow::Result<()> {
        self.context.core_user.unblock_contact(user_id.into()).await
    }

    /// Marks the user as verified or removes the mark.
    pub async fn set_contact_verified(
        &self,
        user_id: UiUserId,
        verified: bool,
    ) -> anyhow::Result<()> {
        self.context
            .core_user
            .set_contact_verified(user_id.into(), verified)
            .await
    }

    /// Records that the user was told that the account deletion was aborted.
    pub async fn account_deletion_abort_reported(&self) -> anyhow::Result<()> {
        self.context
            .core_user
            .mark_account_deletion_abort_reported()
            .await
    }

    /// Deletes the account. Once the deletion completes, the unlink reason is
    /// `AccountDeleted`, also when it completes in the background. A failure
    /// counts as reported to the user.
    pub async fn delete_account(
        &self,
        confirmation_text: &str,
    ) -> anyhow::Result<UiAccountDeletionStatus> {
        ensure!(
            confirmation_text == DELETE_ACCOUNT_CONFIRMATION_TEXT,
            "unexpected confirmation text"
        );
        let status = self.context.core_user.delete_account().await?;
        Ok(status.into())
    }

    pub async fn add_contact_from_group(
        &self,
        chat_id: ChatId,
        user_id: UiUserId,
    ) -> anyhow::Result<ChatId> {
        let prefer_apq = true;
        self.context
            .core_user
            .add_contact_from_group(chat_id, user_id.into(), prefer_apq)
            .await
    }

    pub async fn check_username_exists(
        &self,
        username: UiUsername,
    ) -> anyhow::Result<Option<UsernameHash>> {
        let username = Username::new(username.plaintext)?;
        self.context.core_user.check_username_exists(username).await
    }

    /// Returns the pair of safety codes of the logged-in user and the given user.
    ///
    /// The order of the codes is stable and is determined by their lexicographical order.
    #[frb(type_64bit_int)]
    pub async fn safety_codes(&self, other_user_id: UiUserId) -> anyhow::Result<[u64; 12]> {
        let mut first = self
            .context
            .core_user
            .safety_code(self.context.core_user.user_id())
            .await?;
        let mut second = self
            .context
            .core_user
            .safety_code(&other_user_id.into())
            .await?;
        if first > second {
            std::mem::swap(&mut first, &mut second);
        }
        let mut code = [0; 12];
        let (prefix, suffix) = code.split_at_mut(6);
        prefix.copy_from_slice(&first.to_chunks());
        suffix.copy_from_slice(&second.to_chunks());
        Ok(code)
    }

    pub async fn upload_logs(&self, cache_dir: String) -> anyhow::Result<String> {
        let compressed_logs = tar_logs(cache_dir)?;

        let (attachment_metadata, download_url) = self
            .core_user()
            .upload_user_attachment(StorageObjectType::DebugLogs, compressed_logs)
            .await?
            .map_err(|_| anyhow::format_err!("failed to upload user attachment"))?;

        use base64::{Engine as _, engine::general_purpose::URL_SAFE};
        let encoded_download_url = URL_SAFE.encode(download_url.as_str());

        let mut log_browse_url = Url::parse("https://logs.air.ms")?;
        log_browse_url
            .query_pairs_mut()
            .append_pair("object", &encoded_download_url);
        log_browse_url.set_fragment(Some(&format!(
            "encryption_key={},nonce={}",
            hex::encode(attachment_metadata.encryption_key()),
            hex::encode(attachment_metadata.nonce())
        )));

        Ok(log_browse_url.to_string())
    }
}

impl Drop for UserCubitBase {
    fn drop(&mut self) {
        self.cancel.cancel();
    }
}

/// Reusable context of this cubit in background tasks.
#[frb(ignore)]
#[derive(Debug, Clone)]
struct CubitContext {
    state_tx: watch::Sender<UiUser>,
    core_user: CoreUser,
    app_state: watch::Receiver<AppState>,
    notification_policy: watch::Receiver<NotificationPolicy>,
    notification_service: NotificationService,
    /// Reconnects the queue stream
    queue_restart: Arc<Notify>,
    /// Unix time of the last event on the queue stream. Wall clock, which keeps
    /// running while the device sleeps.
    queue_last_event_at: Arc<AtomicI64>,
}

impl CubitContext {
    /// Re-reads the account state whenever the own user is updated.
    fn spawn_reload_account_state(&self, cancel: CancellationToken) {
        let core_user = self.core_user.clone();
        let state_tx = self.state_tx.clone();
        let mut notifications = core_user.db_notifications();
        spawn_from_sync(async move {
            let own_user = DbEntityId::User(core_user.user_id().clone());
            loop {
                let notification = tokio::select! {
                    _ = cancel.cancelled() => return,
                    notification = notifications.next() => notification,
                };
                let Some(notification) = notification else {
                    return;
                };
                if notification.ops.contains_key(&own_user) {
                    UiUser::reload_account_state(&state_tx, &core_user).await;
                }
            }
        });
    }

    fn spawn_emit_stored_notifications(&self, cancel: CancellationToken) {
        let core_user = self.core_user.clone();
        let app_state = self.app_state.clone();
        spawn_from_sync(async move {
            if let Err(error) = Self::emit_stored_notifications(core_user, app_state, cancel).await
            {
                error!(%error, "Failed to emit stored notifications");
            }
        });
    }

    /// Emit persisted store notifications.
    ///
    /// Background push handlers (iOS NSE, Android WorkManager) persist store
    /// notifications to the database. We drain them on two triggers:
    /// - when the app goes into the foreground, and
    /// - when we got a signal from the push handler.
    async fn emit_stored_notifications(
        core_user: CoreUser,
        mut app_state: watch::Receiver<AppState>,
        cancel: CancellationToken,
    ) -> anyhow::Result<()> {
        let pending = core_user.db_notifications_pending();
        loop {
            let should_drain = tokio::select! {
                // We got cancelled, let's abort
                _ = cancel.cancelled() => return Ok(()),
                // State change, we only want to drain when we go into foreground
                _ = app_state.changed() => {
                    matches!(*app_state.borrow_and_update(), AppState::Foreground)
                }
                // We got a signal from the push handler that there are pending
                // notifications, let's drain
                _ = pending.notified() => true,
            };
            if !should_drain {
                // Nothing to do, wait for the next trigger
                continue;
            }
            // Finally eat these yummy notifications! Nom nom nom
            match core_user.dequeue_db_notification().await {
                Ok(store_notification) if !store_notification.is_empty() => {
                    core_user.send_db_notification(store_notification);
                }
                Ok(_) => {}
                Err(error) => {
                    error!(%error, "Failed to dequeue stored notifications");
                }
            }
        }
    }
}

impl CubitContext {
    /// Show OS notifications, as far as the UI's policy and the app state allow.
    async fn show_notifications(&self, mut notifications: Vec<NotificationContent>) {
        let policy = effective_notification_policy(
            *self.app_state.borrow(),
            *self.notification_policy.borrow(),
        );

        debug!(?notifications, ?policy, "send_notification");

        match policy {
            NotificationPolicy::SuppressAll => return,
            NotificationPolicy::SuppressChat { chat_id } => {
                // We don't want to show notifications when
                // - we are on mobile and the notification belongs to the currently open chat
                // - we are on desktop, the app is in the foreground, and the notification belongs to the currently open chat
                if *self.app_state.borrow() != AppState::DesktopBackground {
                    notifications.retain(|notification| notification.chat_id != chat_id);
                }
            }
            NotificationPolicy::AllowAll => (),
        }

        for notification in notifications {
            self.notification_service
                .show_notification(notification)
                .await;
        }
    }
}

/// The policy reflects what is on screen, so it does not apply while nothing
/// is, e.g. when the queue is listened to in the mobile background.
fn effective_notification_policy(
    app_state: AppState,
    policy: NotificationPolicy,
) -> NotificationPolicy {
    match app_state {
        AppState::MobileBackground | AppState::MobileBackgroundListening => {
            NotificationPolicy::AllowAll
        }
        AppState::Foreground | AppState::DesktopBackground => policy,
    }
}

#[cfg(all(test, not(target_os = "android")))]
mod tests {
    #[test]
    fn notifications_not_suppressed_in_mobile_background() {
        let chat_id = ChatId::new(uuid::Uuid::new_v4());
        for policy in [
            NotificationPolicy::SuppressAll,
            NotificationPolicy::SuppressChat { chat_id },
        ] {
            assert_eq!(
                effective_notification_policy(AppState::MobileBackgroundListening, policy),
                NotificationPolicy::AllowAll
            );
            assert_eq!(
                effective_notification_policy(AppState::Foreground, policy),
                policy
            );
        }
    }

    use std::{sync::atomic::Ordering, time::Duration};

    use aircoreclient::{ChatId, MessageId};
    use airserver_test_harness::utils::{core_user_ext::CoreUserExt, setup::TestBackend};
    use flutter_rust_bridge::DartFnFuture;
    use tokio::time::{sleep, timeout};

    use crate::api::notifications::DartNotificationService;

    use super::*;

    fn ready<T: Send + 'static>(value: T) -> DartFnFuture<T> {
        Box::pin(async move { value })
    }

    fn cubit(user: &CoreUser) -> UserCubitBase {
        let service =
            DartNotificationService::new(|_| ready(()), || ready(Vec::new()), |_| ready(()));
        let context = NotificationContextBase::new(&service);
        UserCubitBase::new(&User::from_core_user(user.clone()), &context)
    }

    /// Lets the queue stream follow an app state change.
    async fn settle() {
        sleep(Duration::from_secs(1)).await;
    }

    async fn last_message_id(user: &CoreUser, chat_id: ChatId) -> Option<MessageId> {
        user.last_message(chat_id)
            .await
            .unwrap()
            .map(|message| message.id())
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn listens_in_mobile_background_only_when_asked() {
        let mut setup = TestBackend::single().await;
        let [alice, bob] = Box::pin(setup.add_users()).await;
        let chat_id = setup.connected_group(&alice, &[&bob]).await;
        let cubit = cubit(&bob);

        cubit.set_app_state(AppState::MobileBackground);
        settle().await;
        let before = last_message_id(&bob, chat_id).await;

        alice.send_text(chat_id, "while not listening").await;
        alice.outbound_service().run_once().await;
        sleep(Duration::from_secs(2)).await;
        assert_eq!(
            last_message_id(&bob, chat_id).await,
            before,
            "received without listening"
        );

        cubit.set_app_state(AppState::MobileBackgroundListening);
        timeout(Duration::from_secs(10), async {
            while last_message_id(&bob, chat_id).await == before {
                sleep(Duration::from_millis(50)).await;
            }
        })
        .await
        .expect("not received while listening in the background");

        cubit.close();
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn reconnects_silent_background_stream() {
        let mut setup = TestBackend::single().await;
        let alice = setup.add_user().await;
        let cubit = cubit(&alice);
        let context = &cubit.context;
        let last_event_at = &context.queue_last_event_at;

        // Not listening in the background
        assert!(!context.reconnect_queue_if_silent());
        cubit.set_app_state(AppState::MobileBackground);
        assert!(!context.reconnect_queue_if_silent());

        cubit.set_app_state(AppState::MobileBackgroundListening);
        settle().await;

        // A recent event: no reconnect, which would store the time again
        let recent = Utc::now().timestamp() - 10;
        last_event_at.store(recent, Ordering::Relaxed);
        assert!(context.reconnect_queue_if_silent());
        settle().await;
        assert_eq!(last_event_at.load(Ordering::Relaxed), recent);

        // Silent for long: reconnects
        last_event_at.store(1, Ordering::Relaxed);
        assert!(context.reconnect_queue_if_silent());
        timeout(Duration::from_secs(10), async {
            while last_event_at.load(Ordering::Relaxed) == 1 {
                sleep(Duration::from_millis(50)).await;
            }
        })
        .await
        .expect("did not reconnect");

        cubit.close();
    }
}
