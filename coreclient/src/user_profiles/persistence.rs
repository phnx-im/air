// SPDX-FileCopyrightText: 2023 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

use std::collections::HashMap;

use aircommon::{
    crypto::indexed_aead::keys::UserProfileKeyIndex,
    identifiers::{Fqdn, UserId},
};
use sqlx::{query, query_as};
use tracing::error;
use uuid::Uuid;

use crate::{
    ChatId,
    db::{
        access::{DbAccess, ReadConnection, WriteConnection},
        id_set::json_id_set,
    },
};

use super::{Asset, IndexedUserProfile, UserProfile, display_name::BaseDisplayName};

impl IndexedUserProfile {
    /// Stores this [`BaseIndexedUserProfile`].
    ///
    /// Will return an error if there already exists a user profile with the same user id.
    pub(super) async fn store(
        &self,
        mut connection: impl WriteConnection,
        notify: bool,
    ) -> sqlx::Result<()> {
        let uuid = self.user_id.uuid();
        let domain = self.user_id.domain();
        let epoch = self.epoch as i64;
        query!(
            "INSERT INTO user (
                user_uuid,
                user_domain,
                epoch,
                decryption_key_index,
                display_name,
                profile_picture
            ) VALUES (?, ?, ?, ?, ?, ?)",
            uuid,
            domain,
            epoch,
            self.decryption_key_index,
            self.display_name,
            self.profile_picture,
        )
        .execute(connection.as_mut())
        .await?;
        if notify {
            connection.notifier().update(self.user_id.clone());
        }
        Ok(())
    }

    /// Update the user's display name and profile picture in the database.
    pub(crate) async fn update(&self, mut connection: impl WriteConnection) -> sqlx::Result<()> {
        let uuid = self.user_id.uuid();
        let domain = self.user_id.domain();
        let epoch = self.epoch as i64;
        query!(
            "UPDATE user SET
                epoch = ?3,
                decryption_key_index = ?4,
                display_name = ?5,
                profile_picture = ?6
            WHERE user_uuid = ?1 AND user_domain = ?2",
            uuid,
            domain,
            epoch,
            self.decryption_key_index,
            self.display_name,
            self.profile_picture
        )
        .execute(connection.as_mut())
        .await?;
        connection.notifier().update(self.user_id.clone());
        Ok(())
    }
}

struct SqlUser {
    epoch: u64,
    decryption_key_index: UserProfileKeyIndex,
    display_name: BaseDisplayName<true>,
    profile_picture: Option<Asset>,
}

impl From<(UserId, SqlUser)> for IndexedUserProfile {
    fn from(
        (
            user_id,
            SqlUser {
                epoch,
                decryption_key_index,
                display_name,
                profile_picture,
            },
        ): (UserId, SqlUser),
    ) -> Self {
        Self {
            user_id,
            epoch,
            decryption_key_index,
            display_name,
            profile_picture,
        }
    }
}

impl IndexedUserProfile {
    pub(crate) async fn load(
        mut connection: impl ReadConnection,
        user_id: &UserId,
    ) -> sqlx::Result<Option<Self>> {
        let uuid = user_id.uuid();
        let domain = user_id.domain();
        query_as!(
            SqlUser,
            r#"SELECT
                epoch AS "epoch: _",
                decryption_key_index AS "decryption_key_index: _",
                display_name AS "display_name: _",
                profile_picture AS "profile_picture: _"
            FROM user
            WHERE user_uuid = ? AND user_domain = ?"#,
            uuid,
            domain,
        )
        .fetch_optional(connection.as_mut())
        .await
        .map(|res| res.map(|user| (user_id.clone(), user).into()))
    }

    /// Loads the profiles of the connection users of the chats with the given
    /// ids.
    ///
    /// A chat without a connection user, or whose user has no stored profile,
    /// has no entry.
    pub(crate) async fn load_for_chats(
        mut connection: impl ReadConnection,
        chat_ids: &[ChatId],
    ) -> sqlx::Result<HashMap<ChatId, Self>> {
        let ids = json_id_set(chat_ids.iter().map(|id| id.uuid.as_bytes()));
        let rows = query!(
            r#"SELECT
                c.chat_id AS "chat_id: ChatId",
                u.user_uuid AS "user_uuid: Uuid",
                u.user_domain AS "user_domain: Fqdn",
                u.epoch AS "epoch: u64",
                u.decryption_key_index AS "decryption_key_index: UserProfileKeyIndex",
                u.display_name AS "display_name: BaseDisplayName<true>",
                u.profile_picture AS "profile_picture: Asset"
            FROM chat c
            INNER JOIN user u ON u.user_uuid = c.connection_user_uuid
                AND u.user_domain = c.connection_user_domain
            WHERE c.chat_id IN (SELECT unhex(value) FROM json_each(?))"#,
            ids,
        )
        .fetch_all(connection.as_mut())
        .await?;
        Ok(rows
            .into_iter()
            .map(|row| {
                let user_id = UserId::new(row.user_uuid, row.user_domain);
                let user = SqlUser {
                    epoch: row.epoch,
                    decryption_key_index: row.decryption_key_index,
                    display_name: row.display_name,
                    profile_picture: row.profile_picture,
                };
                (row.chat_id, (user_id, user).into())
            })
            .collect())
    }
}

impl UserProfile {
    /// Loads a user profile
    ///
    /// In case of an error, or if the user profile is not found, the client id is used as a
    /// fallback.
    pub(crate) async fn load(connection: impl ReadConnection, user_id: &UserId) -> Self {
        IndexedUserProfile::load(connection, user_id)
            .await
            .inspect_err(|error| {
                error!(%error, "Error loading user profile; fallback to user_id");
            })
            .ok()
            .flatten()
            .map(UserProfile::from)
            .unwrap_or_else(|| UserProfile::from_user_id(user_id))
    }

    /// Public API for loading a user profile from the database directly.
    pub async fn load_from_db(
        db_access: &DbAccess,
        user_id: &UserId,
    ) -> sqlx::Result<Option<Self>> {
        IndexedUserProfile::load(db_access.read().await?, user_id)
            .await
            .map(|res| res.map(From::from))
    }
}

#[cfg(test)]
mod tests {
    use aircommon::crypto::indexed_aead::keys::UserProfileKey;
    use sqlx::SqlitePool;

    use crate::{Asset, db::access::DbAccess, key_stores::indexed_keys::StorableIndexedKey};

    use super::*;

    fn test_profile() -> (IndexedUserProfile, UserProfileKey) {
        let user_id = UserId::random("localhost".parse().unwrap());
        let user_profile_key = UserProfileKey::random(&user_id).unwrap();
        let user_profile = IndexedUserProfile {
            user_id,
            epoch: 0,
            decryption_key_index: user_profile_key.index().clone(),
            display_name: "Alice".parse().unwrap(),
            profile_picture: Some(Asset::Value(vec![1, 2, 3])),
        };
        (user_profile, user_profile_key)
    }

    #[sqlx::test]
    async fn store_load(pool: SqlitePool) -> anyhow::Result<()> {
        let pool = DbAccess::for_tests(pool);
        let (profile, key) = test_profile();

        key.store(pool.write().await?).await?;

        profile.store(pool.write().await?, true).await?;
        let loaded = IndexedUserProfile::load(pool.read().await?, &profile.user_id)
            .await?
            .expect("profile exists");
        assert_eq!(loaded, profile);

        let mut new_profile = profile.clone();
        new_profile.display_name = "Alice In Wonderland".parse()?;
        new_profile.profile_picture = None;

        // store again doesn't work
        let store_err = new_profile
            .store(pool.write().await?, true)
            .await
            .expect_err("profile does not exist");
        assert!(matches!(store_err, sqlx::Error::Database(_)));

        Ok(())
    }

    #[sqlx::test]
    async fn update_load(pool: SqlitePool) -> anyhow::Result<()> {
        let pool = DbAccess::for_tests(pool);

        let (profile, key) = test_profile();
        key.store(pool.write().await?).await?;

        profile.store(pool.write().await?, true).await?;
        let loaded = IndexedUserProfile::load(pool.read().await?, &profile.user_id)
            .await?
            .expect("profile exists");
        assert_eq!(loaded, profile);

        let mut new_profile = profile.clone();
        new_profile.display_name = "Alice In Wonderland".parse()?;
        new_profile.profile_picture = None;

        new_profile.update(pool.write().await?).await?;
        let loaded = IndexedUserProfile::load(pool.read().await?, &profile.user_id)
            .await?
            .expect("profile exists");
        assert_ne!(loaded, profile);
        assert_eq!(loaded, new_profile);

        Ok(())
    }
}
