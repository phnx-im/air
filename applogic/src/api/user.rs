// SPDX-FileCopyrightText: 2024 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

//! User features

use std::cmp::Reverse;

pub(crate) use aircommon::messages::push_token::PushToken;
pub(crate) use aircoreclient::{TimedTaskDebugInfo, UserDebugInfo};

use aircommon::{
    identifiers::{Fqdn, UserId},
    messages::push_token::PushTokenOperator,
};
use aircoreclient::{
    Asset, UserProfile,
    clients::{
        CoreUser,
        store::{ClientRecord, ClientRecordState},
    },
    open_client_db,
};
use anyhow::Result;
use flutter_rust_bridge::frb;
use tracing::error;
use uuid::Uuid;

use crate::outgoing_store::{OutgoingStore, ProcessKind};

use super::{
    registration::{CreateUserError, RegistrationChallenge},
    types::{UiClientRecord, UiUserId, UiUserProfile},
};

fn into_create_user_error(error: impl std::fmt::Display) -> CreateUserError {
    CreateUserError::Other {
        message: error.to_string(),
    }
}

/// Platform specific push token
pub enum PlatformPushToken {
    Apple(String),
    Google(String),
}

impl From<PlatformPushToken> for PushToken {
    fn from(platform_push_token: PlatformPushToken) -> Self {
        match platform_push_token {
            PlatformPushToken::Apple(token) => PushToken::new(PushTokenOperator::Apple, token),
            PlatformPushToken::Google(token) => PushToken::new(PushTokenOperator::Google, token),
        }
    }
}

/// The user of the app
///
/// Responsible for loading or creating/registering the user.
// TODO: Most likely, it makes sense to move this to the `user_cubit` module. The loading and
// creation can be free functions there. The other functionality can be attach to the `UserCubit`.
//
// See <https://github.com/phnx-im/air/issues/297>
pub struct User {
    pub(crate) user: CoreUser,
    pub(crate) outgoing: OutgoingStore,
}

impl User {
    pub(crate) fn from_core_user(core_user: CoreUser, outgoing: OutgoingStore) -> Self {
        Self {
            user: core_user,
            outgoing,
        }
    }

    /// User of the app process with a cleaned outgoing store.
    pub(crate) async fn with_db_path(core_user: CoreUser, db_path: &str) -> Self {
        let outgoing = OutgoingStore::new(db_path, core_user.client_record_id(), ProcessKind::App);
        let user = Self::from_core_user(core_user, outgoing);
        user.clean_outgoing().await;
        user
    }

    /// Deletes the outgoing files that dead processes of the own kind left
    /// behind.
    ///
    /// Must run before the process stages any file.
    pub(crate) async fn clean_outgoing(&self) {
        if let Err(error) = self.outgoing.clean(&self.user).await {
            error!(%error, "Failed to clean outgoing files");
        }
    }

    /// Creates a new user with a generated `uuid` at the domain `domain`.
    ///
    /// The challenge is carried only when the server asked for one. Sending one
    /// it did not ask for would spend it for nothing.
    pub async fn new(
        domain: String,
        path: String,
        push_token: Option<PlatformPushToken>,
        display_name: String,
        profile_picture: Option<Vec<u8>>,
        challenge: Option<RegistrationChallenge>,
    ) -> Result<User, CreateUserError> {
        let domain: Fqdn = domain.parse().map_err(into_create_user_error)?;
        let user_id = UserId::new(Uuid::new_v4(), domain);

        let user = CoreUser::new(user_id, &path, push_token.map(|p| p.into()), challenge)
            .await
            .map_err(CreateUserError::from_anyhow)?;

        let user_profile = UserProfile {
            user_id: user.user_id().clone(),
            display_name: display_name.parse().map_err(into_create_user_error)?,
            profile_picture: profile_picture.map(Asset::Value),
        };

        if let Err(error) = CoreUser::set_own_user_profile(&user, user_profile).await {
            error!(%error, "Could not set own user profile");
        }

        Ok(Self::with_db_path(user, &path).await)
    }

    /// Loads all client records from the air database
    ///
    /// Also tries to load user profile from the client database. In case the client database
    /// cannot be opened, the client record is skipped.
    pub async fn load_client_records(db_path: String) -> Result<Vec<UiClientRecord>> {
        let mut ui_records = Vec::new();
        for record in ClientRecord::load_all_from_air_db(&db_path).await? {
            match load_ui_record(&db_path, &record).await {
                Ok(record) => ui_records.push(record),
                Err(error) => {
                    error!(%error, ?record.user_id, "failed to load client record");
                }
            }
        }
        ui_records.reverse();
        Ok(ui_records)
    }

    pub async fn load(db_path: String, client_record_id: Uuid) -> anyhow::Result<Self> {
        let user = CoreUser::load(&db_path, client_record_id).await?;
        Ok(Self::with_db_path(user, &db_path).await)
    }

    /// Loads the default user from the given database path
    ///
    /// Returns in this order:
    /// * the default most recent user with finished registration, or if none
    /// * the most recent user with finished registration, or if none
    /// * the most recent user, if any.
    pub async fn load_default(path: String) -> Result<Option<Self>> {
        let user = Self::load_default_for(path, ProcessKind::App).await?;
        if let Some(user) = &user {
            user.clean_outgoing().await;
        }
        Ok(user)
    }

    /// Loads the default user like [`Self::load_default`] with the outgoing
    /// store of a process of `kind`.
    ///
    /// Does not clean the store.
    pub(crate) async fn load_default_for(path: String, kind: ProcessKind) -> Result<Option<Self>> {
        let mut records = ClientRecord::load_all_from_air_db(&path).await?;
        records.sort_unstable_by_key(|record| {
            let is_finished = matches!(record.client_record_state, ClientRecordState::Finished);
            Reverse((record.is_default, is_finished, record.created_at))
        });

        let mut loaded_user = None;
        for client_record in records {
            match CoreUser::load(&path, client_record.client_record_id).await {
                Ok(user) => {
                    loaded_user = Some(user);
                    break;
                }
                Err(error) => {
                    error!(
                        %client_record.client_record_id,
                        ?client_record.user_id, %error, "Failed to load user"
                    )
                }
            };
        }

        let Some(user) = loaded_user else {
            return Ok(None);
        };

        let outgoing = OutgoingStore::new(&path, user.client_record_id(), kind);
        Ok(Some(Self::from_core_user(user, outgoing)))
    }

    /// Update the push token.
    #[frb(positional)]
    pub async fn update_push_token(&self, push_token: Option<PlatformPushToken>) -> Result<()> {
        self.user
            .update_push_token(push_token.map(|p| p.into()))
            .await?;
        Ok(())
    }

    /// Stop background work gracefully and wait for completion.
    #[frb(positional)]
    pub async fn prepare_for_background(&self) -> Result<()> {
        self.user.stop_outbound_service().await;
        Ok(())
    }

    /// Signals the foreground drainer that background push handlers have
    /// persisted new store notifications.
    #[frb(sync)]
    pub fn signal_pending_store_notifications(&self) {
        self.user.signal_pending_db_notifications();
    }

    /// The unique identifier of the logged in user
    #[frb(getter, sync)]
    pub fn user_id(&self) -> UiUserId {
        self.user.user_id().clone().into()
    }

    /// Random UUID naming this client's DB file and identifying its client record.
    #[frb(getter, sync)]
    pub fn client_record_id(&self) -> Uuid {
        self.user.client_record_id()
    }

    pub async fn user_debug_info(&self) -> Result<UserDebugInfo> {
        self.user.user_debug_info().await
    }

    /// Force a timed task to run as soon as possible.
    #[frb(positional)]
    pub async fn trigger_timed_task(&self, id: Vec<u8>) -> Result<()> {
        self.user.trigger_timed_task(id).await?;
        Ok(())
    }

    /// Erase the self group and its chat from the local database.
    pub async fn danger_reset_self_group(&self) -> Result<()> {
        self.user.danger_reset_self_group().await
    }

    /// Re-fetch the profiles of all groups and contacts in the background.
    pub async fn refresh_all_profiles(&self) {
        self.user.spawn_refresh_all_profiles();
    }
}

#[frb(mirror(UserDebugInfo))]
pub struct _UserDebugInfo {
    pub user_id: String,
    pub timed_tasks: Vec<TimedTaskDebugInfo>,
    pub add_username_token_count: u32,
    pub invitation_code_token_count: u32,
    pub connect_username_token_count: u32,
}

#[frb(mirror(TimedTaskDebugInfo))]
pub struct _TimedTaskDebugInfo {
    pub id: Vec<u8>,
    pub name: String,
    pub scheduled_at: chrono::DateTime<chrono::Utc>,
}

async fn load_ui_record(db_path: &str, record: &ClientRecord) -> anyhow::Result<UiClientRecord> {
    let db = open_client_db(db_path, record.client_record_id).await?;
    let user_profile = UserProfile::load_from_db(&db, &record.user_id)
        .await?
        .map(UiUserProfile::from_profile)
        .unwrap_or_else(|| UiUserProfile::from_user_id(record.user_id.clone()));
    Ok(UiClientRecord {
        client_record_id: record.client_record_id,
        user_id: record.user_id.clone().into(),
        created_at: record.created_at,
        user_profile,
        is_finished: record.client_record_state == ClientRecordState::Finished,
    })
}
