// SPDX-FileCopyrightText: 2023 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

use std::{
    collections::HashSet,
    mem,
    sync::{Arc, Weak},
};

pub use airapiclient::as_api::AsListenUsernameResponder;
pub use airapiclient::qs_api::{QsListenResponder, QueueKeepAlive};
use airapiclient::{
    ApiClient, ApiClientInitError, ConnectionConfig, as_api::AsRequestError,
    ds_api::DsAttachmentTarget, qs_api::QsRequestError,
};
use aircommon::{
    credentials::{
        UserCredential, UserCredentialCsr, UserCredentialPayload,
        keys::{LeafSigningKey, UserSigningKey},
    },
    crypto::{
        RatchetDecryptionKey,
        aead::keys::WelcomeAttributionInfoEarKey,
        errors::EncryptionError,
        kdf::keys::RatchetSecret,
        signatures::keys::{QsClientSigningKey, QsUserSigningKey},
    },
    identifiers::{QsClientId, QsReference, QsUserId, UserId},
    limits::MAX_CONNECTION_PACKAGES_PER_REQUEST,
    messages::{FriendshipToken, QueueMessage, push_token::PushToken},
    registration::RegistrationChallenge,
    time::TimeStamp,
};
pub use airprotos::auth_service::v1::{UsernameQueueMessage, username_queue_message};
use airprotos::common::v1::Version;
pub use airprotos::delivery_service::v1::StorageObjectType;
pub use airprotos::queue_service::v1::{ListenResponse, QueueEventPayload, listen_response};
use anyhow::{Context, Result, anyhow, ensure};
use chrono::{DateTime, Utc};
use openmls::prelude::Ciphersuite;
use own_client_info::OwnClientInfo;

use serde::{Deserialize, Serialize};
use sqlx::{Row, query};
use store::ClientRecord;
use tokio::sync::{Mutex, Notify};
use tokio::task::spawn_blocking;
use tokio_stream::{Stream, StreamExt};
use tokio_util::sync::DropGuard;
use tonic::Status;
use tracing::{debug, error, info, warn};
use url::Url;
use uuid::Uuid;

use crate::{
    Asset, ChatMuted, PartialContact, StoredRequest, UsernameRecord,
    clients::{
        attachment::AttachmentLimits,
        event_loop::{EventLoop, EventLoopSender},
        process::process_as::keep_failed_username_message,
    },
    contacts::{TargetedMessageContact, UsernameContact},
    db::access::{DbAccess, ReadConnection, WriteConnection, WriteDbTransaction},
    groups::{Group, self_group::SelfGroupNotJoinedYet},
    job::{Job, JobContext, JobContextDb, JobError},
    key_stores::queue_ratchets::StorableQsQueueRatchet,
    link_preview::LinkPreviewFetcher,
    outbound_service::{OutboundService, resync::Resync},
    utils::{
        global_lock::GlobalLock,
        image::resize_profile_image,
        persistence::{delete_client_database, open_lock_file},
    },
};
use crate::{ChatId, ChatStatus, UnreadCounts, key_stores::as_credentials::AsCredentials};
use crate::{ContactType, user_profiles::UserProfile};
use crate::{
    MessageId,
    chats::{
        Chat,
        messages::{ChatMessage, TimestampedMessage},
    },
    contacts::Contact,
    db::notification::DbNotification,
    key_stores::MemoryUserKeyStore,
    user_profiles::IndexedUserProfile,
    utils::persistence::{open_air_db, open_client_db},
};

use self::{api_clients::ApiClients, create_user::InitialUserState, store::UserCreationState};

pub use delete_account::AccountDeletionStatus;
pub use message::MarkChatAsRead;
pub use sibling_client_state::SiblingClientStates;

pub(crate) mod add_contact;
pub(crate) mod api_clients;
pub(crate) mod attachment;
mod badge_count;
pub(crate) mod block_contact;
pub mod chats;
pub(crate) mod compose;
pub(crate) mod connection_offer;
pub(crate) mod contact_verification;
mod create_user;
pub mod debug_info;
mod delete_account;
mod event_loop;
pub(crate) mod invitation_code;
pub(crate) mod invite_users;
pub(crate) mod linked_devices;
mod message;
pub mod multi_device;
pub(crate) mod own_client_info;
mod persistence;
pub mod process;
pub(crate) mod push_token_state;
mod reactions;
mod refresh_profiles;
pub mod registration;
mod remove_users;
pub(crate) mod safety_code;
pub(crate) mod self_group_outbox;
mod sibling_client_state;
pub mod store;
pub mod targeted_message;
#[cfg(any(feature = "test_utils", test))]
mod test_utils;
#[cfg(test)]
mod tests;
pub(crate) mod update_key;
mod user_profile;
pub(crate) mod user_settings;

pub(crate) const CIPHERSUITE: Ciphersuite =
    Ciphersuite::MLS_128_DHKEMX25519_AES128GCM_SHA256_Ed25519;

#[cfg(not(feature = "test_utils"))]
pub(crate) const CONNECTION_PACKAGES: usize = 50;

#[cfg(feature = "test_utils")]
pub(crate) const CONNECTION_PACKAGES: usize = 5;

// A pool is published in one request.
const _: () = assert!(CONNECTION_PACKAGES <= MAX_CONNECTION_PACKAGES_PER_REQUEST);

#[derive(Debug, Clone)]
pub struct CoreUser {
    pub(crate) inner: Arc<CoreUserInner>,
}

#[derive(Debug)]
pub(crate) struct CoreUserInner {
    db: DbAccess,
    client_record_id: Uuid,
    api_clients: ApiClients,
    http_client: reqwest::Client,
    pub(crate) link_preview_fetcher: LinkPreviewFetcher,
    qs_user_id: QsUserId,
    qs_client_id: QsClientId,
    key_store: MemoryUserKeyStore,
    db_notifications_pending: Arc<Notify>,
    outbound_service: OutboundService,
    event_loop_sender: EventLoopSender,
    event_loop_cancel: DropGuard,
    pub(crate) self_group_creation: Mutex<()>,
    pub(crate) attachment_limits: AttachmentLimits,
}

impl CoreUserInner {
    pub(crate) fn upgrade(weak: &Weak<Self>) -> Option<CoreUser> {
        weak.upgrade().map(|inner| CoreUser { inner })
    }
}

impl CoreUser {
    /// Create a new user with the given `user_id`.
    ///
    /// If a user with this name already exists, this will overwrite that user.
    pub async fn new(
        user_id: UserId,
        db_path: &str,
        push_token: Option<PushToken>,
        challenge: Option<RegistrationChallenge>,
    ) -> Result<Self> {
        Self::new_impl(user_id, None, db_path, push_token, challenge).await
    }

    /// Same as [`new`], but allows to override the server URL.
    #[cfg(feature = "test_utils")]
    pub async fn with_server_url(
        user_id: UserId,
        server_url: Option<Url>,
        db_path: &str,
        push_token: Option<PushToken>,
        challenge: Option<RegistrationChallenge>,
    ) -> Result<Self> {
        Self::new_impl(user_id, server_url, db_path, push_token, challenge).await
    }

    async fn new_impl(
        user_id: UserId,
        server_url: Option<Url>,
        db_path: &str,
        push_token: Option<PushToken>,
        challenge: Option<RegistrationChallenge>,
    ) -> Result<Self> {
        info!(?user_id, "creating new user");

        // Open the air db to store the client record
        let air_db = open_air_db(db_path).await?;

        // Open client specific db
        let client_record_id = Uuid::new_v4();
        let client_db = open_client_db(db_path, client_record_id).await?;

        let global_lock = open_lock_file(db_path)?;

        Self::new_with_dbs(
            user_id,
            client_record_id,
            server_url,
            push_token,
            air_db,
            client_db,
            global_lock,
            challenge,
        )
        .await
    }

    #[expect(clippy::too_many_arguments)]
    async fn new_with_dbs(
        user_id: UserId,
        client_record_id: Uuid,
        server_url: Option<Url>,
        push_token: Option<PushToken>,
        air_db: DbAccess,
        client_db: DbAccess,
        global_lock: GlobalLock,
        challenge: Option<RegistrationChallenge>,
    ) -> Result<Self> {
        let api_clients = ApiClients::new(user_id.domain().clone(), server_url.clone());

        let user_creation_state =
            UserCreationState::new(&client_db, &air_db, user_id, client_record_id, push_token)
                .await?;

        let final_state = user_creation_state
            .complete_user_creation(
                &air_db,
                &client_db,
                client_record_id,
                &api_clients,
                challenge,
            )
            .await?;

        OwnClientInfo {
            qs_user_id: *final_state.qs_user_id(),
            qs_client_id: *final_state.qs_client_id(),
            user_id: final_state.user_id().clone(),
            client_id: Uuid::new_v4(),
            self_group_id: None,          // Created lazily on first use
            self_group_signing_key: None, // Same as above
        }
        .store(client_db.write().await?)
        .await?;

        let self_user =
            final_state.into_self_user(client_db, client_record_id, api_clients, global_lock);
        let mut connection = self_user.db().write().await?;
        self_user
            .publish_own_device_entry(&mut connection, Utc::now())
            .await;
        self_user.spawn_ensure_self_group(&mut connection).await;

        Ok(self_user)
    }

    /// Load the client identified by `client_record_id` from the database.
    ///
    /// If a user creation process of this client was interrupted before, this
    /// will resume that process.
    pub async fn load(db_path: &str, client_record_id: Uuid) -> Result<CoreUser> {
        Self::load_impl(db_path, client_record_id, None).await
    }

    /// Same as [`load`], but allows to override the server URL.
    #[cfg(feature = "test_utils")]
    pub async fn load_with_server_url(
        db_path: &str,
        client_record_id: Uuid,
        server_url: Option<Url>,
    ) -> Result<CoreUser> {
        Self::load_impl(db_path, client_record_id, server_url).await
    }

    async fn load_impl(
        db_path: &str,
        client_record_id: Uuid,
        server_url: Option<Url>,
    ) -> Result<CoreUser> {
        let air_db = open_air_db(db_path).await?;
        let record = ClientRecord::load(air_db.read().await?, client_record_id)
            .await?
            .context("missing client record")?;
        let user_id = record.user_id;
        let client_db = open_client_db(db_path, client_record_id).await?;

        let user_creation_state =
            UserCreationState::load_and_upgrade(client_db.write().await?, &user_id)
                .await?
                .context("missing user creation state")?;
        let api_clients = ApiClients::new(user_id.domain().clone(), server_url);
        // A resumed registration carries no challenge. If the AS step is still
        // pending and the server wants one, the caller is told to ask again.
        let final_state = user_creation_state
            .complete_user_creation(&air_db, &client_db, client_record_id, &api_clients, None)
            .await?;

        ClientRecord::set_default(air_db.write().await?, client_record_id).await?;

        let global_lock = open_lock_file(db_path)?;

        let self_user =
            final_state.into_self_user(client_db, client_record_id, api_clients, global_lock);

        // Use the same write connection to speed up the happy path.
        let mut connection = self_user.db().write().await?;
        if let Err(error) = self_user.sign_self_group_credential(&mut connection).await {
            // An unsigned credential stays valid, so a failure must not stop the client from
            // starting.
            error!(%error, "failed to sign the self-group credential");
        }
        self_user
            .publish_own_device_entry(&mut connection, record.created_at)
            .await;
        self_user.spawn_ensure_self_group(&mut connection).await;
        match self_user.continue_account_deletion(&mut connection).await {
            // Dropped, so the start doesn't wait for the deletion to finish.
            Ok(_deletion_done) => {}
            Err(error) => error!(%error, "failed to continue the account deletion"),
        }

        Ok(self_user)
    }

    /// Spawns [`Self::ensure_self_group`] unless the self group and chat exist.
    ///
    /// The spawn task is not awaited, so an offline start doesn't wait for the DS.
    async fn spawn_ensure_self_group(&self, mut connection: impl ReadConnection) {
        let is_set_up = async {
            let Some(group_id) = OwnClientInfo::load_self_group_id(&mut connection).await? else {
                return Ok(false);
            };
            Ok::<_, sqlx::Error>(
                ChatId::load_from_group_id(&mut connection, &group_id)
                    .await?
                    .is_some(),
            )
        };
        if is_set_up.await.unwrap_or(false) {
            return;
        }

        let self_user = self.clone();
        let cancel = self.inner.event_loop_cancel.token().clone();
        tokio::spawn(async move {
            let result = tokio::select! {
                result = Box::pin(self_user.ensure_self_group()) => result,
                _ = cancel.cancelled() => {
                    debug!("user closed, skipping the self group creation");
                    return;
                }
            };
            match result {
                Ok(_) => {}
                Err(error) if error.is::<SelfGroupNotJoinedYet>() => {
                    debug!("self group not joined yet, skipping its creation");
                }
                Err(error) => {
                    error!(%error, "failed to ensure the self group, retrying on next start");
                }
            }
        });
    }

    /// Signs the stored self-group credential if it is unsigned.
    pub(crate) async fn sign_self_group_credential(
        &self,
        mut connection: impl WriteConnection,
    ) -> anyhow::Result<()> {
        // Most loads find a signed credential, so check it without a transaction.
        let unsigned = OwnClientInfo::load(&mut connection)
            .await?
            .self_group_signing_key
            .is_some_and(|signing_key| !signing_key.credential().is_signed());
        if !unsigned {
            return Ok(());
        }
        // Read the key again in the transaction, so that a key another process stored in the
        // meantime isn't overwritten.
        connection
            .with_transaction(async |txn| -> anyhow::Result<()> {
                let Some(mut signing_key) =
                    OwnClientInfo::load(&mut *txn).await?.self_group_signing_key
                else {
                    return Ok(());
                };
                if signing_key.credential().is_signed() {
                    return Ok(());
                }
                signing_key.sign_credential(self.signing_key())?;
                OwnClientInfo::update_self_group_signing_key(&mut *txn, &signing_key).await?;
                Ok(())
            })
            .await
    }

    /// Publishes this device's linked-devices entry.
    ///
    /// A missing entry only degrades the device list to a fallback label, so it
    /// must never stop a client from starting.
    async fn publish_own_device_entry(
        &self,
        connection: impl WriteConnection,
        created_at: DateTime<Utc>,
    ) {
        if let Err(error) = self.ensure_own_device_entry(connection, created_at).await {
            error!(%error, "failed to publish this device's linked-devices entry");
        }
    }

    /// Delete this user on the server and locally.
    ///
    /// The user database is also deleted. The client record is removed from the air database.
    pub async fn delete(self, db_path: &str) -> anyhow::Result<()> {
        let client_record_id = self.client_record_id();
        self.delete_ephemeral().await?;
        delete_client_database(db_path, client_record_id).await?;
        Ok(())
    }

    /// Delete this user on the server.
    ///
    /// The local database and client record are not touched.
    pub async fn delete_ephemeral(self) -> anyhow::Result<()> {
        self.inner
            .api_clients
            .default_client()?
            .as_delete_user(self.user_id().clone(), &self.inner.key_store.signing_key)
            .await?;
        Ok(())
    }

    pub fn version() -> &'static Version {
        ApiClient::version()
    }

    pub(crate) fn db(&self) -> &DbAccess {
        &self.inner.db
    }

    /// Random UUID naming this client's DB file and identifying its client record
    pub fn client_record_id(&self) -> Uuid {
        self.inner.client_record_id
    }

    pub(crate) fn signing_key(&self) -> &UserSigningKey {
        &self.inner.key_store.signing_key
    }

    pub(crate) async fn attachment_signer(
        &self,
        target: &DsAttachmentTarget<'_>,
    ) -> anyhow::Result<LeafSigningKey> {
        OwnClientInfo::signer_for_attachment_target(
            self.db().read().await?,
            target,
            self.signing_key(),
        )
        .await
    }

    pub(crate) fn api_clients(&self) -> &ApiClients {
        &self.inner.api_clients
    }

    pub(crate) fn api_client(&self) -> anyhow::Result<ApiClient> {
        Ok(self.inner.api_clients.default_client()?)
    }

    pub(crate) fn http_client(&self) -> reqwest::Client {
        self.inner.http_client.clone()
    }

    pub fn outbound_service(&self) -> &OutboundService {
        &self.inner.outbound_service
    }

    /// Stop the outbound service and wait until it is fully stopped.
    pub async fn stop_outbound_service(&self) {
        self.inner.outbound_service.stop().await;
    }

    /// Stops local background work and closes this user's database connections.
    pub async fn close_local_database(&self) {
        self.inner.event_loop_cancel.token().cancel();
        self.stop_outbound_service().await;
        self.inner.db.close().await;
    }

    pub(crate) fn key_store(&self) -> &MemoryUserKeyStore {
        &self.inner.key_store
    }

    pub fn send_db_notification(&self, notification: DbNotification) {
        if !notification.is_empty() {
            self.inner.db.notifier_tx.notify(notification);
        }
    }

    /// Subscribes to db notifications.
    ///
    /// All notifications sent after this function was called are observed as items of the returned
    /// stream.
    pub fn db_notifications(&self) -> impl Stream<Item = Arc<DbNotification>> + Send + 'static {
        self.inner.db.notifier_tx.subscribe()
    }

    /// Subscribes to pending db notifications.
    ///
    /// Unlike [`Self::db_notifications`], this function does not remove stored notifications from
    /// the persisted queue.
    pub fn pending_db_notifications(
        &self,
    ) -> impl Iterator<Item = Arc<DbNotification>> + Send + 'static {
        self.inner.db.notifier_tx.subscribe_iter()
    }

    pub async fn enqueue_db_notification(&self, notification: &DbNotification) -> Result<()> {
        notification.enqueue(self.db().write().await?).await?;
        Ok(())
    }

    pub async fn dequeue_db_notification(&self) -> Result<DbNotification> {
        Ok(DbNotification::dequeue(self.db().write().await?).await?)
    }

    /// Signals that new db notifications were persisted and should be drained.
    pub fn signal_pending_db_notifications(&self) {
        self.inner.db_notifications_pending.notify_one();
    }

    /// Notify handle.
    pub fn db_notifications_pending(&self) -> Arc<Notify> {
        self.inner.db_notifications_pending.clone()
    }

    pub async fn set_own_user_profile(&self, mut user_profile: UserProfile) -> Result<UserProfile> {
        ensure!(
            &user_profile.user_id == self.user_id(),
            "Can't set user profile for users other than the current user"
        );
        if let Some(profile_picture) = &mut user_profile.profile_picture {
            // Only resize the profile picture if it has changed, to avoid
            // needless re-encoding.
            let current = self.own_user_profile().await?;
            if current.profile_picture.as_ref() != Some(profile_picture) {
                match profile_picture {
                    Asset::Value(image_bytes) => {
                        let bytes = mem::take(image_bytes);
                        *image_bytes =
                            spawn_blocking(move || resize_profile_image(&bytes)).await??;
                    }
                }
            }
        }
        self.update_user_profile(user_profile.clone()).await?;
        Ok(user_profile)
    }

    /// Get the user profile of the user with the given [`AsClientId`].
    ///
    /// In case of an error, or if the user profile is not found, the client id is used as a
    /// fallback.
    pub async fn user_profile(&self, user_id: &UserId) -> UserProfile {
        match self.db().read().await {
            Ok(connection) => UserProfile::load(connection, user_id).await,
            Err(error) => {
                error!(%error, "Error loading user profile; fallback to user_id");
                UserProfile::from_user_id(user_id)
            }
        }
    }

    /// Fetch and process messages from all username queues.
    ///
    /// Returns where the new contact requests were stored.
    pub async fn fetch_and_process_username_messages(&self) -> Result<Vec<StoredRequest>> {
        let mut stored_requests = Vec::new();
        Self::drain_username_messages(self, async |record, responder, message| {
            let Some(message_id) = message.message_id else {
                error!("no message id in username queue message");
                return false;
            };
            let created_at = message.created_at.map(TimeStamp::from);
            match self
                .process_username_queue_message(record.username.clone(), message)
                .await
            {
                Ok(stored) => {
                    stored_requests.extend(stored);
                }
                Err(error) => {
                    error!(%error, "failed to process username queue message");
                    if keep_failed_username_message(&error, created_at) {
                        return false;
                    }
                }
            }
            responder.ack(message_id.into()).await;
            true
        })
        .await?;
        Ok(stored_requests)
    }

    /// Fetches all messages from all username queues and returns them.
    ///
    /// Used in integration tests
    pub async fn fetch_username_messages(&self) -> Result<Vec<UsernameQueueMessage>> {
        let mut messages = Vec::new();
        Self::drain_username_messages(self, async |_record, responder, message| {
            let Some(message_id) = message.message_id else {
                error!("no message id in username queue message");
                return false;
            };
            // ack the message independently of the result of processing the message
            responder.ack(message_id.into()).await;
            messages.push(message);
            true
        })
        .await?;
        Ok(messages)
    }

    async fn drain_username_messages(
        &self,
        mut on_message: impl AsyncFnMut(
            &UsernameRecord,
            &AsListenUsernameResponder,
            UsernameQueueMessage,
        ) -> bool,
    ) -> Result<()> {
        let records = self.username_records().await?;
        let api_client = self.api_client()?;

        for record in records {
            let mut acked_anything = false;
            let (mut stream, responder) = api_client
                .as_listen_username(record.hash, &record.signing_key)
                .await?;
            let drained = loop {
                match stream.next().await {
                    // Incoming message
                    Some(Ok(Some(message))) => {
                        if on_message(&record, &responder, message).await {
                            acked_anything = true;
                        }
                    }
                    // Queue empty marker => drain done, confirm acks below
                    Some(Ok(None)) => break true,
                    // Terminal status => stream is over, ack not confirmed
                    Some(Err(error)) => {
                        warn!(%error, "username listen stream failed during drain");
                        break false;
                    }
                    // EOF without our half-close (old server) => stream is over
                    None => break false,
                }
            };
            if drained && acked_anything {
                // half-close the request stream, then wait for the server to apply all acks
                responder.close(&mut stream).await;
            }
        }
        Ok(())
    }

    /// Fetches all messages from the QS queue.
    ///
    /// Must *not* be used outside of integration tests, because the messages are not acked.
    pub async fn qs_fetch_messages(&self) -> Result<Vec<QueueMessage>> {
        let (mut stream, _responder) = self.listen_queue().await?;
        let mut messages: Vec<QueueMessage> = Vec::new();

        while let Some(Ok(message)) = stream.next().await {
            match message.event {
                Some(listen_response::Event::Empty(_)) => break,
                Some(listen_response::Event::Message(queue_message)) => {
                    if let Ok(queue_message) = queue_message.try_into() {
                        messages.push(queue_message);
                    }
                }
                Some(listen_response::Event::Payload(_))
                | Some(listen_response::Event::VersionStatus(_))
                | Some(listen_response::Event::SiblingClientState(_))
                | Some(listen_response::Event::KeepAlive(_))
                | None => {}
            }
        }

        Ok(messages)
    }

    pub async fn contacts(&self) -> sqlx::Result<Vec<Contact>> {
        let contacts = Contact::load_all(self.db().read().await?).await?;
        Ok(contacts)
    }

    pub async fn contacts_with_supported_features(&self) -> sqlx::Result<Vec<Contact>> {
        let mut connection = self.db().read().await?;
        let mut contacts = Contact::load_all(&mut connection).await?;
        for contact in contacts.iter_mut() {
            contact.augment_supported_features(&mut connection).await?;
        }
        Ok(contacts)
    }

    pub async fn contact_type(&self, user_id: &UserId) -> anyhow::Result<Option<ContactType>> {
        if let Some(contact) = self.try_contact(user_id).await? {
            Ok(Some(ContactType::Full(contact)))
        } else if let Some(targeted_message_contact) =
            self.try_targeted_message_contact(user_id).await?
        {
            Ok(Some(ContactType::Partial(PartialContact::TargetedMessage(
                targeted_message_contact,
            ))))
        } else {
            Ok(None)
        }
    }

    pub async fn contact(&self, user_id: &UserId) -> Option<Contact> {
        self.try_contact(user_id).await.ok().flatten()
    }

    pub async fn try_contact(&self, user_id: &UserId) -> sqlx::Result<Option<Contact>> {
        Contact::load(self.db().read().await?, user_id).await
    }

    pub async fn try_targeted_message_contact(
        &self,
        user_id: &UserId,
    ) -> sqlx::Result<Option<TargetedMessageContact>> {
        TargetedMessageContact::load(self.db().read().await?, user_id).await
    }

    pub async fn username_contacts(&self) -> sqlx::Result<Vec<UsernameContact>> {
        UsernameContact::load_all(self.db().read().await?).await
    }

    pub async fn targeted_message_contacts(&self) -> sqlx::Result<Vec<TargetedMessageContact>> {
        TargetedMessageContact::load_all(self.db().read().await?).await
    }

    pub(crate) fn create_own_client_reference(&self) -> Result<QsReference, EncryptionError> {
        self.inner
            .key_store
            .create_own_client_reference(&self.inner.qs_client_id)
    }

    /// Returns None if there is no chat with the given id.
    pub async fn mls_chat_participants(&self, chat_id: ChatId) -> Option<HashSet<UserId>> {
        self.try_mls_chat_participants(chat_id).await.ok()?
    }

    pub(crate) async fn try_mls_chat_participants(
        &self,
        chat_id: ChatId,
    ) -> Result<Option<HashSet<UserId>>> {
        self.db()
            .with_read_transaction(async |txn| {
                Ok(Group::load_with_chat_id(&mut *txn, chat_id)
                    .await?
                    .map(|group| group.members().collect()))
            })
            .await
    }

    /// Returns None if there is no chat with the given id.
    pub async fn chat_is_apq(&self, chat_id: ChatId) -> Option<bool> {
        Chat::load_is_apq(self.db().read().await.ok()?, chat_id)
            .await
            .ok()
    }

    /// The members the chat had when it became inactive, if it recorded any,
    /// otherwise the members from the room state of its group.
    pub async fn chat_participants(&self, chat: &Chat) -> Option<HashSet<UserId>> {
        let chat_id = chat.id();
        match chat.status() {
            ChatStatus::Inactive(inactive) if !inactive.past_members().is_empty() => {
                return Some(inactive.past_members().iter().cloned().collect());
            }
            ChatStatus::Inactive(_)
            | ChatStatus::Pending
            | ChatStatus::Active
            | ChatStatus::Blocked => {}
        }
        Group::load_participants(self.db().read().await.ok()?, chat_id)
            .await
            .inspect_err(|error| {
                error!(%error, %chat_id, "Failed to load chat participants");
            })
            .ok()
            .flatten()
    }

    pub async fn pending_removes(&self, chat_id: ChatId) -> Option<Vec<UserId>> {
        Group::load_with_chat_id(self.db().read().await.ok()?, chat_id)
            .await
            .ok()?
            .map(|group| {
                group
                    .pending_removes()
                    .into_iter()
                    .map(|(_, removed)| removed)
                    .collect()
            })
    }

    pub async fn listen_queue(
        &self,
    ) -> Result<
        (
            impl Stream<Item = Result<ListenResponse, Status>> + use<>,
            QsListenResponder,
        ),
        ListenQueueError,
    > {
        self.listen_queue_with(QueueKeepAlive::Client).await
    }

    /// Like [`Self::listen_queue`], with the given way to keep it alive.
    ///
    /// [`QueueKeepAlive::Server`] is for listening in the background without
    /// push notifications. It uses a new connection without HTTP/2 PINGs on
    /// every call, since a dead one would go unnoticed otherwise.
    pub async fn listen_queue_with(
        &self,
        keep_alive: QueueKeepAlive,
    ) -> Result<
        (
            impl Stream<Item = Result<ListenResponse, Status>> + use<>,
            QsListenResponder,
        ),
        ListenQueueError,
    > {
        let api_clients = &self.inner.api_clients;
        let api_client = match keep_alive {
            QueueKeepAlive::Client => api_clients.default_client()?,
            QueueKeepAlive::Server(_) => api_clients.new_default_client(ConnectionConfig {
                http2_keep_alive: None,
            })?,
        };
        let queue_ratchet = StorableQsQueueRatchet::load(self.db().read().await?).await?;
        let sequence_number_start = queue_ratchet.sequence_number();
        debug!(
            sequence_number_start,
            "listening to QS queue from sequence number"
        );
        let client_signing_key = &self.inner.key_store.qs_client_signing_key;
        let (stream, responder) = api_client
            .qs_listen_queue(
                self.inner.qs_client_id,
                sequence_number_start,
                client_signing_key,
                keep_alive,
            )
            .await?;
        Ok((stream, responder))
    }

    pub async fn listen_username(
        &self,
        username_record: &UsernameRecord,
    ) -> Result<
        (
            impl Stream<Item = Option<UsernameQueueMessage>> + Send + 'static,
            AsListenUsernameResponder,
        ),
        ListenUsernameError,
    > {
        let api_client = self.inner.api_clients.default_client()?;
        match api_client
            .as_listen_username(username_record.hash, &username_record.signing_key)
            .await
        {
            Ok((stream, responder)) => Ok((
                stream.map_while(|result| {
                    result
                        .inspect_err(|error| error!(%error, "username listen stream failed"))
                        .ok()
                }),
                responder,
            )),
            Err(error) => {
                // We remove the username locally if it is not found
                if error.is_not_found() {
                    warn!(
                        "Username {} not found on the server, removing locally",
                        &username_record.username.plaintext()
                    );
                    let _ = self
                        .remove_username_locally(&username_record.username)
                        .await;
                }
                Err(error.into())
            }
        }
    }

    /// Mark all messages in the chat with the given chat id and
    /// with a timestamp older than the given timestamp as read.
    pub async fn mark_as_read<T: IntoIterator<Item = (ChatId, DateTime<Utc>)> + Send>(
        &self,
        mark_as_read_data: T,
    ) -> anyhow::Result<()> {
        self.db()
            .with_write_transaction(async |txn| Chat::mark_as_read(txn, mark_as_read_data).await)
            .await?;
        Ok(())
    }

    /// Returns how many messages are marked as unread across all chats.
    pub async fn global_unread_messages_count(&self) -> sqlx::Result<usize> {
        Chat::global_unread_message_count(self.db().read().await?, self.user_id()).await
    }

    /// Returns how many messages in the chat with the given ID are
    /// marked as unread.
    pub async fn unread_messages_count(&self, chat_id: ChatId) -> usize {
        self.unread_counts(chat_id).await.messages
    }

    /// Returns how many messages in the chat with the given ID are marked as
    /// unread, and how many of them mention the local user.
    pub async fn unread_counts(&self, chat_id: ChatId) -> UnreadCounts {
        let Ok(connection) = self
            .db()
            .read()
            .await
            .inspect_err(|error| error!(%error, "Failed to get read connection"))
        else {
            return UnreadCounts::default();
        };
        Chat::unread_counts(connection, chat_id, self.user_id())
            .await
            .inspect_err(|error| error!(%error, "Error while fetching unread counts"))
            .unwrap_or_default()
    }

    pub async fn set_chat_muted_until(
        &self,
        chat_id: ChatId,
        muted_until: Option<ChatMuted>,
    ) -> anyhow::Result<()> {
        self.db()
            .with_write_transaction(async |txn| {
                crate::chats::persistence::set_and_park_mute(txn, chat_id, muted_until).await
            })
            .await?;
        self.outbound_service().notify_pending_chat_operations();
        Ok(())
    }

    /// Advance the chat notification watermark.
    ///
    /// Called when user dismisses a notification. Never moves backwards.
    pub async fn set_chat_notified_until(
        &self,
        chat_id: ChatId,
        notified_until: DateTime<Utc>,
    ) -> anyhow::Result<()> {
        self.db()
            .with_write_transaction(async |txn| {
                Chat::set_notified_until(txn, chat_id, notified_until).await?;
                Ok(())
            })
            .await
    }

    /// Schedules the client's push token update on the QS.
    pub async fn update_push_token(&self, push_token: Option<PushToken>) -> Result<()> {
        let should_notify =
            push_token_state::mark_pending_if_changed(self.db().write().await?, push_token).await?;

        if should_notify {
            info!("Scheduling push token update");
            self.outbound_service().notify_push_token_update();
        }
        Ok(())
    }

    pub fn user_id(&self) -> &UserId {
        self.inner.key_store.signing_key.credential().user_id()
    }

    pub(crate) async fn store_new_messages(
        txn: &mut WriteDbTransaction<'_>,
        chat_id: ChatId,
        group_messages: Vec<TimestampedMessage>,
    ) -> Result<Vec<ChatMessage>> {
        let mut stored_messages = Vec::with_capacity(group_messages.len());
        for timestamped_message in group_messages {
            let message_id = MessageId::random();
            let message = ChatMessage::new(chat_id, message_id, timestamped_message);
            message.store(&mut *txn).await?;
            Self::store_attachments(&mut *txn, &message).await?;
            stored_messages.push(message);
        }
        Ok(stored_messages)
    }

    /// Returns the user profile of this [`CoreUser`].
    pub async fn own_user_profile(&self) -> sqlx::Result<UserProfile> {
        IndexedUserProfile::load(self.db().read().await?, self.user_id())
            .await
            // We unwrap here, because we know that the user exists.
            .map(|user_option| user_option.unwrap().into())
    }

    pub async fn report_spam(&self, spammer_id: UserId) -> anyhow::Result<()> {
        self.inner
            .api_clients
            .default_client()?
            .as_report_spam(
                self.user_id().clone(),
                spammer_id,
                &self.inner.key_store.signing_key,
            )
            .await?;
        Ok(())
    }

    /// This function goes through all tables of the database and returns all columns that contain the query.
    pub async fn scan_database(&self, query: &str, strict: bool) -> anyhow::Result<Vec<String>> {
        self.db()
            .with_read_transaction(async |txn| {
                let tables = query!("SELECT name FROM sqlite_schema WHERE type='table'")
                    .fetch_all(txn.as_mut())
                    .await?;

                let mut result = Vec::new();

                for table in tables {
                    for row in sqlx::query(sqlx::AssertSqlSafe(format!(
                        "SELECT * FROM '{}'",
                        table.name.unwrap()
                    )))
                    .fetch_all(txn.as_mut())
                    .await?
                    {
                        for i in 0..row.len() {
                            let string = if let Ok(column) = row.try_get::<String, _>(i) {
                                column
                            } else if let Ok(column) = row.try_get::<Vec<u8>, _>(i) {
                                String::from_utf8_lossy(&column).to_string()
                            } else {
                                // Unable to decode this type
                                continue;
                            };

                            if string.contains(query) {
                                result.push(string.to_string());
                                continue;
                            }

                            if !strict {
                                // Try again without 0x18, because that's the CBOR unsigned byte indicator for Vec<u8>
                                let string2 = string.replace('\x18', "");
                                if string2.contains(query) {
                                    result.push(string.to_string());
                                    continue;
                                }
                            }
                        }
                    }
                }

                Ok(result)
            })
            .await
    }

    pub(crate) async fn execute_job<T, E, JobType>(&self, job: JobType) -> Result<T, JobError<E>>
    where
        T: Send,
        E: std::error::Error + Send + Sync + 'static,
        JobType: Job<Output = T, DomainError = E>,
    {
        let mut context = JobContext {
            api_clients: &self.inner.api_clients,
            http_client: &self.inner.http_client,
            db: JobContextDb::Db(self.inner.db.clone()),
            key_store: &self.inner.key_store,
            now: Utc::now(),
            qs_client_id: &self.inner.qs_client_id,
        };
        job.execute(&mut context).await
    }

    pub async fn chat_is_pending(
        &self,
        group_id: &openmls::prelude::GroupId,
    ) -> anyhow::Result<bool> {
        Group::pending_commit_failed(self.db().read().await?, group_id).await
    }

    /// Whether the resync queued for this group was given up on.
    pub async fn chat_resync_failed(
        &self,
        group_id: &openmls::prelude::GroupId,
    ) -> anyhow::Result<bool> {
        Ok(Resync::is_failed(self.db().read().await?, group_id).await?)
    }

    /// Whether `group_id` is this client's own self group.
    pub async fn chat_is_self_group(
        &self,
        group_id: &openmls::prelude::GroupId,
    ) -> anyhow::Result<bool> {
        Ok(OwnClientInfo::is_own_self_group(self.db().read().await?, group_id).await?)
    }
}

/// Error which can occur when listening to the queue.
#[derive(Debug, thiserror::Error)]
pub enum ListenQueueError {
    #[error(transparent)]
    Sqlx(#[from] sqlx::Error),
    #[error(transparent)]
    ApiClient(#[from] ApiClientInitError),
    #[error(transparent)]
    Qs(#[from] QsRequestError),
}

impl ListenQueueError {
    pub fn is_unsupported_version(&self) -> bool {
        match self {
            Self::Qs(error) => error.is_unsupported_version(),
            _ => false,
        }
    }
}

/// Error which can occur when listening to a username.
#[derive(Debug, thiserror::Error)]
pub enum ListenUsernameError {
    #[error(transparent)]
    ApiClient(#[from] ApiClientInitError),
    #[error(transparent)]
    As(#[from] AsRequestError),
}

impl ListenUsernameError {
    pub fn is_unsupported_version(&self) -> bool {
        match self {
            Self::As(error) => error.is_unsupported_version(),
            _ => false,
        }
    }
}
