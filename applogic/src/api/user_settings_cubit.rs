// SPDX-FileCopyrightText: 2025 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

use std::sync::Arc;

use aircoreclient::{
    DefaultEmojiSkinToneSetting, DeleteExpiredContactRequestsSetting, DeveloperModeSetting,
    ExperimentalFeaturesSetting, GenerateLinkPreviewsSetting, LimitAnimatedImagesLoopsSetting,
    ReadReceiptsSetting, UserSetting,
    clients::CoreUser,
    db::notification::{DbEntityId, DbNotification},
};
use anyhow::{anyhow, bail};
use chrono::{DateTime, Utc};
use flutter_rust_bridge::frb;
use tokio::sync::watch;
use tokio_stream::{Stream, StreamExt};
use tokio_util::sync::CancellationToken;
use tracing::debug;

use crate::{
    StreamSink,
    api::user::User,
    util::{Cubit, CubitCore, spawn_from_sync},
};

/// Which theme the app uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppThemeMode {
    /// Follow the theme of the operating system.
    System,
    Light,
    Dark,
}

#[derive(Debug, Clone)]
#[frb(dart_metadata = ("freezed"))]
pub struct UserSettings {
    pub locale: Option<String>,
    pub interface_scale: Option<f64>,
    #[frb(default = "AppThemeMode.system")]
    pub theme_mode: AppThemeMode,
    #[frb(default = 240.0)]
    pub sidebar_width: f64,
    #[frb(default = false)]
    pub send_on_enter: bool,
    #[frb(default = false)]
    pub limit_animated_images_loops: bool,
    #[frb(default = true)]
    pub read_receipts: bool,
    /// Whether contact requests that expired are deleted instead of kept as a
    /// record. Synced across the user's devices.
    #[frb(default = false)]
    pub delete_expired_contact_requests: bool,
    /// Whether the developer surface is unlocked on this device.
    #[frb(default = false)]
    pub developer_mode: bool,
    /// Whether experimental features are on. Only in effect while
    /// `developer_mode` is.
    #[frb(default = false)]
    pub experimental_features: bool,
    /// Index into the client `EmojiSkinTone` enum (0 = default/none).
    #[frb(default = 0)]
    pub default_emoji_skin_tone: u8,
    /// Whether to generate a link preview for the first link in the composer.
    #[frb(default = true)]
    pub generate_link_previews: bool,
    /// The version expiry announced by the server that the user dismissed the
    /// update banner for. A different announced expiry shows the banner again.
    pub dismissed_version_expiry: Option<DateTime<Utc>>,
}

impl Default for UserSettings {
    #[frb(ignore)]
    fn default() -> Self {
        Self {
            locale: None,
            interface_scale: None,
            theme_mode: AppThemeMode::System,
            sidebar_width: 240.0,
            send_on_enter: false,
            limit_animated_images_loops: false,
            read_receipts: true,
            delete_expired_contact_requests: false,
            developer_mode: false,
            experimental_features: false,
            default_emoji_skin_tone: 0,
            generate_link_previews: true,
            dismissed_version_expiry: None,
        }
    }
}

/// Loads the persisted user settings. Missing rows keep the defaults.
pub async fn load_user_settings(user: &User) -> UserSettings {
    let core_user = &user.user;

    let locale = core_user.user_setting().await;
    let interface_scale = core_user.user_setting().await;
    let theme_mode = core_user.user_setting().await;
    let sidebar_width = core_user.user_setting().await;
    let send_on_enter = core_user.user_setting().await;
    let limit_animated_images_loops = core_user.user_setting().await;
    let read_receipts = core_user.user_setting().await;
    let delete_expired_contact_requests = core_user.user_setting().await;
    let developer_mode = core_user.user_setting().await;
    let experimental_features = core_user.user_setting().await;
    let default_emoji_skin_tone = core_user.user_setting().await;
    let generate_link_previews = core_user.user_setting().await;
    let dismissed_version_expiry = core_user.user_setting().await;

    let defaults = UserSettings::default();
    UserSettings {
        locale: locale.map(|LocaleSetting(value)| value),
        interface_scale: interface_scale.map(|InterfaceScaleSetting(value)| value),
        theme_mode: theme_mode.map_or(defaults.theme_mode, |ThemeModeSetting(value)| value),
        sidebar_width: sidebar_width
            .map_or(defaults.sidebar_width, |SidebarWidthSetting(value)| value),
        send_on_enter: send_on_enter
            .map_or(defaults.send_on_enter, |SendOnEnterSetting(value)| value),
        limit_animated_images_loops: limit_animated_images_loops.map_or(
            defaults.limit_animated_images_loops,
            |LimitAnimatedImagesLoopsSetting(value)| value,
        ),
        read_receipts: read_receipts
            .map_or(defaults.read_receipts, |ReadReceiptsSetting(value)| value),
        delete_expired_contact_requests: delete_expired_contact_requests.map_or(
            defaults.delete_expired_contact_requests,
            |DeleteExpiredContactRequestsSetting(value)| value,
        ),
        developer_mode: developer_mode
            .map_or(defaults.developer_mode, |DeveloperModeSetting(value)| value),
        experimental_features: experimental_features.map_or(
            defaults.experimental_features,
            |ExperimentalFeaturesSetting(value)| value,
        ),
        default_emoji_skin_tone: default_emoji_skin_tone.map_or(
            defaults.default_emoji_skin_tone,
            |DefaultEmojiSkinToneSetting(value)| value,
        ),
        generate_link_previews: generate_link_previews.map_or(
            defaults.generate_link_previews,
            |GenerateLinkPreviewsSetting(value)| value,
        ),
        dismissed_version_expiry: dismissed_version_expiry
            .map(|DismissedVersionExpirySetting(value)| value),
    }
}

#[frb(opaque)]
pub struct UserSettingsCubitBase {
    core: CubitCore<UserSettings>,
    core_user: CoreUser,
}

impl UserSettingsCubitBase {
    /// Creates a cubit for `user` starting from the `initial` settings.
    ///
    /// Callers load `initial` with [`load_user_settings`]. Synced settings are
    /// re-read in the background, see [`settings_listener`].
    #[frb(sync)]
    pub fn new(user: &User, initial: UserSettings) -> Self {
        let core_user = user.user.clone();

        // `db_notifications` observes every notification sent after this call,
        // and the underlying broadcast channel buffers them until the listener
        // task first polls the stream. A change applied while the task does its
        // initial re-read is therefore delivered rather than lost.
        let notifications = core_user.db_notifications();

        let core = CubitCore::with_initial_state(initial);

        spawn_from_sync(settings_listener(
            core_user.clone(),
            notifications,
            core.state_tx().clone(),
            core.cancellation_token().clone(),
        ));

        Self { core, core_user }
    }

    // Cubit interface

    pub fn close(&self) {
        self.core.close();
    }

    #[frb(getter, sync)]
    pub fn is_closed(&self) -> bool {
        self.core.is_closed()
    }

    #[frb(getter, sync)]
    pub fn state(&self) -> UserSettings {
        self.core.state()
    }

    pub async fn stream(&self, sink: StreamSink<UserSettings>) {
        self.core.stream(sink).await;
    }

    // Cubit methods

    pub async fn set_locale(&self, value: String) -> anyhow::Result<()> {
        if self.core.state_tx().borrow().locale.as_deref() == Some(value.as_str()) {
            return Ok(());
        }
        self.core_user
            .set_user_setting(&LocaleSetting(value.clone()))
            .await?;
        self.core
            .state_tx()
            .send_modify(|state| state.locale = Some(value));
        Ok(())
    }

    pub async fn set_interface_scale(&self, value: f64) -> anyhow::Result<()> {
        if self.core.state_tx().borrow().interface_scale == Some(value) {
            return Ok(());
        }
        self.core_user
            .set_user_setting(&InterfaceScaleSetting(value))
            .await?;
        self.core
            .state_tx()
            .send_modify(|state| state.interface_scale = Some(value));
        Ok(())
    }

    pub async fn set_theme_mode(&self, value: AppThemeMode) -> anyhow::Result<()> {
        if self.core.state_tx().borrow().theme_mode == value {
            return Ok(());
        }
        self.core_user
            .set_user_setting(&ThemeModeSetting(value))
            .await?;
        self.core
            .state_tx()
            .send_modify(|state| state.theme_mode = value);
        Ok(())
    }

    pub async fn set_sidebar_width(&self, value: f64) -> anyhow::Result<()> {
        if self.core.state_tx().borrow().sidebar_width == value {
            return Ok(());
        }
        self.core_user
            .set_user_setting(&SidebarWidthSetting(value))
            .await?;
        self.core
            .state_tx()
            .send_modify(|state| state.sidebar_width = value);
        Ok(())
    }

    pub async fn set_send_on_enter(&self, value: bool) -> anyhow::Result<()> {
        if self.core.state_tx().borrow().send_on_enter == value {
            return Ok(());
        }
        self.core_user
            .set_user_setting(&SendOnEnterSetting(value))
            .await?;
        self.core
            .state_tx()
            .send_modify(|state| state.send_on_enter = value);
        Ok(())
    }

    pub async fn set_limit_animated_images_loops(&self, value: bool) -> anyhow::Result<()> {
        if self.core.state_tx().borrow().limit_animated_images_loops == value {
            return Ok(());
        }
        self.core_user
            .set_synced_user_setting(&LimitAnimatedImagesLoopsSetting(value))
            .await?;
        self.core
            .state_tx()
            .send_modify(|state| state.limit_animated_images_loops = value);
        Ok(())
    }

    pub async fn set_read_receipts(&self, value: bool) -> anyhow::Result<()> {
        if self.core.state_tx().borrow().read_receipts == value {
            return Ok(());
        }
        self.core_user
            .set_synced_user_setting(&ReadReceiptsSetting(value))
            .await?;
        self.core
            .state_tx()
            .send_modify(|state| state.read_receipts = value);
        Ok(())
    }

    pub async fn set_delete_expired_contact_requests(&self, value: bool) -> anyhow::Result<()> {
        if self
            .core
            .state_tx()
            .borrow()
            .delete_expired_contact_requests
            == value
        {
            return Ok(());
        }
        self.core_user
            .set_synced_user_setting(&DeleteExpiredContactRequestsSetting(value))
            .await?;
        self.core
            .state_tx()
            .send_modify(|state| state.delete_expired_contact_requests = value);
        Ok(())
    }

    pub async fn set_developer_mode(&self, value: bool) -> anyhow::Result<()> {
        if self.core.state_tx().borrow().developer_mode == value {
            return Ok(());
        }
        self.core_user
            .set_user_setting(&DeveloperModeSetting(value))
            .await?;
        self.core
            .state_tx()
            .send_modify(|state| state.developer_mode = value);
        Ok(())
    }

    pub async fn set_experimental_features(&self, value: bool) -> anyhow::Result<()> {
        if self.core.state_tx().borrow().experimental_features == value {
            return Ok(());
        }
        self.core_user
            .set_user_setting(&ExperimentalFeaturesSetting(value))
            .await?;
        self.core
            .state_tx()
            .send_modify(|state| state.experimental_features = value);
        Ok(())
    }

    pub async fn set_default_emoji_skin_tone(&self, value: u8) -> anyhow::Result<()> {
        if self.core.state_tx().borrow().default_emoji_skin_tone == value {
            return Ok(());
        }
        self.core_user
            .set_synced_user_setting(&DefaultEmojiSkinToneSetting(value))
            .await?;
        self.core
            .state_tx()
            .send_modify(|state| state.default_emoji_skin_tone = value);
        Ok(())
    }

    pub async fn set_generate_link_previews(&self, value: bool) -> anyhow::Result<()> {
        if self.core.state_tx().borrow().generate_link_previews == value {
            return Ok(());
        }
        self.core_user
            .set_synced_user_setting(&GenerateLinkPreviewsSetting(value))
            .await?;
        self.core
            .state_tx()
            .send_modify(|state| state.generate_link_previews = value);
        Ok(())
    }

    pub async fn set_dismissed_version_expiry(&self, value: DateTime<Utc>) -> anyhow::Result<()> {
        if self.core.state_tx().borrow().dismissed_version_expiry == Some(value) {
            return Ok(());
        }
        self.core_user
            .set_user_setting(&DismissedVersionExpirySetting(value))
            .await?;
        self.core
            .state_tx()
            .send_modify(|state| state.dismissed_version_expiry = Some(value));
        Ok(())
    }

    pub(crate) fn subscribe(&self) -> watch::Receiver<UserSettings> {
        self.core.state_tx().subscribe()
    }
}

/// Reloads synced settings into the cubit state when they change out of band.
///
/// Such a change comes from a sibling device's update or from a rollback after
/// a failed send. Both emit a `DbEntityId::UserSetting` notification.
///
/// The constructor takes its snapshot before subscribing to notifications, so a
/// change applied in that window is not reported here. Re-reading the synced
/// settings once before the loop closes that gap. Only synced settings can
/// change out of band, so only they need the re-read.
///
/// Runs until cancelled.
async fn settings_listener(
    core_user: CoreUser,
    mut notifications: impl Stream<Item = Arc<DbNotification>> + Send + Unpin + 'static,
    state_tx: watch::Sender<UserSettings>,
    cancel: CancellationToken,
) {
    reload_synced_settings(&core_user, &state_tx).await;

    loop {
        let notification = tokio::select! {
            _ = cancel.cancelled() => return,
            notification = notifications.next() => match notification {
                Some(notification) => notification,
                None => return,
            },
        };

        let mut reload = false;
        for entity_id in notification.ops.keys() {
            let DbEntityId::UserSetting(key) = entity_id else {
                continue;
            };
            if SYNCED_SETTING_KEYS.contains(&key.as_str()) {
                reload = true;
            } else {
                debug!(%key, "ignoring notification for unhandled user setting");
            }
        }
        if reload {
            reload_synced_settings(&core_user, &state_tx).await;
        }
    }
}

const SYNCED_SETTING_KEYS: [&str; 5] = [
    ReadReceiptsSetting::KEY,
    DefaultEmojiSkinToneSetting::KEY,
    LimitAnimatedImagesLoopsSetting::KEY,
    DeleteExpiredContactRequestsSetting::KEY,
    GenerateLinkPreviewsSetting::KEY,
];

/// Reads the synced settings from the database and emits them if any changed.
///
/// A missing row means a rollback deleted it, so the state falls back to the
/// default.
async fn reload_synced_settings(core_user: &CoreUser, state_tx: &watch::Sender<UserSettings>) {
    let defaults = UserSettings::default();
    let read_receipts = core_user
        .user_setting()
        .await
        .map_or(defaults.read_receipts, |ReadReceiptsSetting(value)| value);
    let default_emoji_skin_tone = core_user.user_setting().await.map_or(
        defaults.default_emoji_skin_tone,
        |DefaultEmojiSkinToneSetting(value)| value,
    );
    let limit_animated_images_loops = core_user.user_setting().await.map_or(
        defaults.limit_animated_images_loops,
        |LimitAnimatedImagesLoopsSetting(value)| value,
    );
    let delete_expired_contact_requests = core_user.user_setting().await.map_or(
        defaults.delete_expired_contact_requests,
        |DeleteExpiredContactRequestsSetting(value)| value,
    );
    let generate_link_previews = core_user.user_setting().await.map_or(
        defaults.generate_link_previews,
        |GenerateLinkPreviewsSetting(value)| value,
    );

    state_tx.send_if_modified(|state| {
        let modified = state.read_receipts != read_receipts
            || state.default_emoji_skin_tone != default_emoji_skin_tone
            || state.limit_animated_images_loops != limit_animated_images_loops
            || state.delete_expired_contact_requests != delete_expired_contact_requests
            || state.generate_link_previews != generate_link_previews;
        state.read_receipts = read_receipts;
        state.default_emoji_skin_tone = default_emoji_skin_tone;
        state.limit_animated_images_loops = limit_animated_images_loops;
        state.delete_expired_contact_requests = delete_expired_contact_requests;
        state.generate_link_previews = generate_link_previews;
        modified
    });
}

/// Device-local, since the banner is dismissed on the device in hand.
///
/// Stored in whole seconds, like the announced expiry it is compared against.
struct DismissedVersionExpirySetting(DateTime<Utc>);

impl UserSetting for DismissedVersionExpirySetting {
    const KEY: &'static str = "dismissed_version_expiry";

    fn encode(&self) -> anyhow::Result<Vec<u8>> {
        Ok(self.0.timestamp().to_be_bytes().to_vec())
    }

    fn decode(bytes: Vec<u8>) -> anyhow::Result<Self> {
        let bytes: [u8; 8] = bytes
            .try_into()
            .map_err(|_| anyhow!("invalid dismissed_version_expiry bytes"))?;
        DateTime::from_timestamp(i64::from_be_bytes(bytes), 0)
            .map(Self)
            .ok_or_else(|| anyhow!("dismissed_version_expiry out of range"))
    }
}

struct InterfaceScaleSetting(f64);

impl UserSetting for InterfaceScaleSetting {
    const KEY: &'static str = "interface_scale";

    fn encode(&self) -> anyhow::Result<Vec<u8>> {
        f64_encode(&self.0)
    }

    fn decode(bytes: Vec<u8>) -> anyhow::Result<Self> {
        f64_decode(bytes).map(Self)
    }
}

/// Device-local, like the system theme it overrides.
struct ThemeModeSetting(AppThemeMode);

impl UserSetting for ThemeModeSetting {
    const KEY: &'static str = "theme_mode";

    fn encode(&self) -> anyhow::Result<Vec<u8>> {
        let value: &[u8] = match self.0 {
            AppThemeMode::System => b"system",
            AppThemeMode::Light => b"light",
            AppThemeMode::Dark => b"dark",
        };
        Ok(value.to_vec())
    }

    fn decode(bytes: Vec<u8>) -> anyhow::Result<Self> {
        match bytes.as_slice() {
            b"system" => Ok(Self(AppThemeMode::System)),
            b"light" => Ok(Self(AppThemeMode::Light)),
            b"dark" => Ok(Self(AppThemeMode::Dark)),
            _ => bail!("invalid theme_mode bytes"),
        }
    }
}

struct SidebarWidthSetting(f64);

impl UserSetting for SidebarWidthSetting {
    const KEY: &'static str = "sidebar_width";

    fn encode(&self) -> anyhow::Result<Vec<u8>> {
        f64_encode(&self.0)
    }

    fn decode(bytes: Vec<u8>) -> anyhow::Result<Self> {
        f64_decode(bytes).map(Self)
    }
}

fn f64_encode(f64: &f64) -> anyhow::Result<Vec<u8>> {
    Ok(f64.to_le_bytes().to_vec())
}

fn f64_decode(bytes: Vec<u8>) -> anyhow::Result<f64> {
    Ok(f64::from_le_bytes(
        bytes.try_into().map_err(|_| anyhow!("invalid f64 bytes"))?,
    ))
}

struct LocaleSetting(String);

impl UserSetting for LocaleSetting {
    const KEY: &'static str = "locale";

    fn encode(&self) -> anyhow::Result<Vec<u8>> {
        Ok(self.0.as_bytes().to_vec())
    }

    fn decode(bytes: Vec<u8>) -> anyhow::Result<Self> {
        let value =
            String::from_utf8(bytes).map_err(|error| anyhow!("invalid locale bytes: {error}"))?;
        Ok(Self(value))
    }
}

struct SendOnEnterSetting(bool);

impl UserSetting for SendOnEnterSetting {
    const KEY: &'static str = "send_on_enter";

    fn encode(&self) -> anyhow::Result<Vec<u8>> {
        Ok(vec![self.0 as u8])
    }

    fn decode(bytes: Vec<u8>) -> anyhow::Result<Self> {
        match bytes.as_slice() {
            [byte] => Ok(Self(*byte != 0)),
            _ => bail!("invalid send_on_enter bytes"),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use airserver_test_harness::utils::{core_user_ext::CoreUserExt, setup::TestBackend};
    use tokio::time::timeout;

    use super::*;

    #[tokio::test(flavor = "multi_thread")]
    async fn sibling_setting_change_reaches_cubit() {
        let mut setup = TestBackend::single().await;
        let alice = setup.add_user().await;
        let alice2 = alice.add_synced_device().await;

        let outgoing = crate::outgoing_store::OutgoingStore::new(
            std::env::temp_dir(),
            alice2.clone(),
            crate::outgoing_store::ProcessKind::App,
        );
        let user2 = User::from_core_user(alice2.clone(), outgoing);
        let cubit = UserSettingsCubitBase::new(&user2, load_user_settings(&user2).await);
        let mut settings = cubit.subscribe();
        assert!(settings.borrow().generate_link_previews);

        alice
            .set_synced_user_setting(&GenerateLinkPreviewsSetting(false))
            .await
            .unwrap();
        alice.outbound_service().run_once().await;
        alice2.drain().await;

        timeout(
            Duration::from_secs(5),
            settings.wait_for(|settings| !settings.generate_link_previews),
        )
        .await
        .expect("sibling change did not reach the cubit")
        .unwrap();

        cubit.close();
    }
}
