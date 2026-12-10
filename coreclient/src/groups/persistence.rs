// SPDX-FileCopyrightText: 2023 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

use std::{
    collections::{HashMap, HashSet},
    ops::Deref,
};

use airapiclient::ds_api::DsAttachmentTarget;
use aircommon::{
    codec::{BlobDecoded, BlobEncoded, PersistenceCodec},
    credentials::{GroupStorageWitness, LeafCredential, RoomPolicyIdentity, UserCredential},
    crypto::aead::keys::{GroupStateEarKey, IdentityLinkWrapperKey},
    identifiers::UserId,
    time::TimeStamp,
};
use airprotos::client::group::GroupData;
use anyhow::{Result, anyhow};
use mimi_room_policy::{RoomState, VerifiedRoomState};
use openmls::group::{GroupId, MlsGroup, MlsGroupState};
use openmls::prelude::{LeafNodeIndex, StagedCommit};
use openmls_traits::{OpenMlsProvider, storage::StorageProvider};
use sqlx::{SqliteConnection, SqliteExecutor, query, query_as, query_scalar};
use tls_codec::Serialize as _;
use tracing::{error, warn};

use crate::{
    ChatId,
    chats::messages::TimestampedMessage,
    clients::own_client_info::OwnClientInfo,
    db::{
        access::{ReadConnection, WriteConnection, WriteDbTransaction},
        id_set::json_id_set,
    },
    groups::PqGroup,
    utils::persistence::{GroupIdRefWrapper, GroupIdWrapper},
};

use super::{
    Group,
    diff::StagedGroupDiff,
    openmls_provider::{AirOpenMlsProvider, storage_provider::purge_group_state},
};

struct SqlGroup {
    group_id: GroupIdWrapper,
    pq_group_id: Option<GroupIdWrapper>,
    identity_link_wrapper_key: IdentityLinkWrapperKey,
    group_state_ear_key: GroupStateEarKey,
    pending_diff: Option<BlobDecoded<StagedGroupDiff>>,
    room_state: Vec<u8>,
    self_updated_at: Option<TimeStamp>,
    pq_self_updated_at: Option<TimeStamp>,
    pending_commit_failed: bool,
}

impl SqlGroup {
    fn augment(
        self,
        connection: &mut SqliteConnection,
        own_user_id: UserId,
    ) -> sqlx::Result<Option<Group>> {
        // TODO: Most likely we want to amortize this loading
        let Some(mls_group) = MlsGroup::load(
            AirOpenMlsProvider::new(connection).storage(),
            &self.group_id.0,
        )?
        else {
            return Ok(None);
        };
        let pq_mls_group = if let Some(pq_group_id) = self.pq_group_id.as_ref() {
            let Some(pq_mls_group) = MlsGroup::load(
                AirOpenMlsProvider::new(connection).storage(),
                &pq_group_id.0,
            )?
            else {
                return Ok(None);
            };
            Some(pq_mls_group)
        } else {
            None
        };
        Ok(Some(self.into_group(mls_group, pq_mls_group, own_user_id)))
    }

    fn into_group(
        self,
        mls_group: MlsGroup,
        pq_mls_group: Option<MlsGroup>,
        own_user_id: UserId,
    ) -> Group {
        let Self {
            group_id: _,
            pq_group_id: _,
            identity_link_wrapper_key,
            group_state_ear_key,
            pending_diff,
            room_state,
            self_updated_at,
            pq_self_updated_at,
            pending_commit_failed,
        } = self;

        let room_state = if let Some(state) = PersistenceCodec::from_slice::<RoomState>(&room_state)
            .ok()
            .and_then(|state| VerifiedRoomState::verify(state).ok())
        {
            state
        } else {
            error!("Failed to load room state. Falling back to default room state.");
            let members: Vec<_> = mls_group
                .members()
                .map(|m| -> anyhow::Result<_> {
                    let credential = LeafCredential::from_credential(&m.credential)?;
                    Ok(credential.user_id(&own_user_id).tls_serialize_detached()?)
                })
                .filter_map(|res| {
                    res.inspect_err(|error| {
                        error!(%error, "Failed to serialize user id for fallback room");
                    })
                    .ok()
                })
                .collect();

            VerifiedRoomState::fallback_room(members)
        };

        let pq = pq_mls_group.map(|mls_group| PqGroup {
            mls_group,
            self_updated_at: pq_self_updated_at,
        });

        Group {
            identity_link_wrapper_key,
            group_state_ear_key,
            mls_group,
            pending_diff: pending_diff.map(|BlobDecoded(diff)| diff),
            room_state,
            self_updated_at,
            pq,
            pending_commit_failed,
            send_message_collision_key: None,
            own_user_id,
        }
    }
}

/// Verification that a group was loaded from the local storage.
struct LocalGroupStorage(GroupId);

// MLS groups are only written to local storage after all leaf credentials have been verified
// against an AS intermediate credential.
impl GroupStorageWitness for LocalGroupStorage {
    fn group_id(&self) -> &GroupId {
        &self.0
    }
}

/// A [`Group`] loaded from local storage, with the guarantee that all
/// leaf credentials have been previously verified against AS credentials.
pub(crate) struct VerifiedGroup(pub(super) Group);

impl VerifiedGroup {
    pub(crate) fn group(&self) -> &Group {
        &self.0
    }

    pub(crate) fn group_mut(&mut self) -> &mut Group {
        &mut self.0
    }

    /// Like [`Group::credential_at`] but without requiring an explicit witness argument.
    pub(crate) fn credential_at(
        &self,
        index: LeafNodeIndex,
    ) -> anyhow::Result<Option<UserCredential>> {
        self.0.credential_at(index, self)
    }

    /// Delegates to [`Group::merge_pending_commit`] using a temporary witness.
    ///
    /// A temporary `LocalGroupStorage` is created to avoid a simultaneous
    /// `&mut self` (for the group) and `&self` (for the witness) borrow conflict.
    pub(crate) async fn merge_pending_commit(
        &mut self,
        txn: &mut WriteDbTransaction<'_>,
        staged_commit_option: impl Into<Option<StagedCommit>>,
        ds_timestamp: TimeStamp,
    ) -> Result<(Vec<TimestampedMessage>, Option<GroupData>)> {
        let witness = LocalGroupStorage(self.0.group_id().clone());
        self.0
            .merge_pending_commit(txn, &witness, staged_commit_option, ds_timestamp)
            .await
    }

    #[cfg(test)]
    pub(crate) fn new_for_test(group: Group) -> Self {
        Self(group)
    }
}

impl Deref for VerifiedGroup {
    type Target = Group;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

// VerifiedGroup can only be constructed via `load_verified` / `load_clean_verified`, which load
// groups from local storage after all leaf credentials have been verified against AS intermediate
// credentials.
impl GroupStorageWitness for VerifiedGroup {
    fn group_id(&self) -> &GroupId {
        self.0.group_id()
    }
}

impl Group {
    pub(crate) async fn store(&self, mut connection: impl WriteConnection) -> sqlx::Result<()> {
        let group_id = GroupIdRefWrapper::from(self.group_id());
        let room_state = BlobEncoded(&self.room_state);
        let pending_diff = self.pending_diff.as_ref().map(BlobEncoded);

        query!(
            r#"INSERT INTO "group" (
                group_id,
                identity_link_wrapper_key,
                group_state_ear_key,
                pending_diff,
                room_state,
                self_updated_at,
                pending_commit_failed
            )
            VALUES (?, ?, ?, ?, ?, ?, ?)"#,
            group_id,
            self.identity_link_wrapper_key,
            self.group_state_ear_key,
            pending_diff,
            room_state,
            self.self_updated_at,
            self.pending_commit_failed,
        )
        .execute(connection.as_mut())
        .await?;

        if let Some(pq) = &self.pq {
            let pq_group_id = GroupIdRefWrapper::from(pq.group_id());
            query!(
                r#"INSERT INTO pq_group (
                    group_id,
                    t_group_id,
                    self_updated_at
                )
                VALUES (?, ?, ?)"#,
                pq_group_id,
                group_id,
                pq.self_updated_at,
            )
            .execute(connection.as_mut())
            .await?;
        }

        Ok(())
    }

    pub(crate) async fn load_clean(
        connection: impl ReadConnection,
        group_id: &GroupId,
    ) -> anyhow::Result<Option<Self>> {
        let Some(group) = Group::load(connection, group_id).await? else {
            return Ok(None);
        };
        group.ensure_clean()?;
        Ok(Some(group))
    }

    pub(crate) async fn load_clean_verified(
        connection: impl ReadConnection,
        group_id: &GroupId,
    ) -> anyhow::Result<Option<VerifiedGroup>> {
        Ok(Self::load_clean(connection, group_id)
            .await?
            .map(VerifiedGroup))
    }

    pub(crate) async fn load_with_chat_id_clean(
        connection: impl ReadConnection,
        chat_id: ChatId,
    ) -> anyhow::Result<Option<Self>> {
        let Some(group) = Group::load_with_chat_id(connection, chat_id).await? else {
            return Ok(None);
        };
        group.ensure_clean()?;
        Ok(Some(group))
    }

    pub(crate) async fn load_with_chat_id_clean_verified(
        connection: impl ReadConnection,
        chat_id: ChatId,
    ) -> anyhow::Result<Option<VerifiedGroup>> {
        Ok(Self::load_with_chat_id_clean(connection, chat_id)
            .await?
            .map(VerifiedGroup))
    }

    pub(crate) async fn load_verified(
        connection: impl ReadConnection,
        group_id: &GroupId,
    ) -> sqlx::Result<Option<VerifiedGroup>> {
        Ok(Self::load(connection, group_id).await?.map(VerifiedGroup))
    }

    pub(crate) async fn load_verified_with_chat_id(
        connection: impl ReadConnection,
        chat_id: ChatId,
    ) -> sqlx::Result<Option<VerifiedGroup>> {
        Ok(Self::load_with_chat_id(connection, chat_id)
            .await?
            .map(VerifiedGroup))
    }

    /// Resolve the own user id and finish loading `sql_group`.
    async fn finish_load(
        sql_group: Option<SqlGroup>,
        mut connection: impl ReadConnection,
    ) -> sqlx::Result<Option<Self>> {
        let Some(sql_group) = sql_group else {
            return Ok(None);
        };
        let own_user_id = OwnClientInfo::load_user_id(&mut connection).await?;
        sql_group.augment(connection.as_mut(), own_user_id)
    }

    pub(crate) async fn load(
        mut connection: impl ReadConnection,
        group_id: &GroupId,
    ) -> sqlx::Result<Option<Self>> {
        let group_id = GroupIdRefWrapper::from(group_id);
        let sql_group = query_as!(
            SqlGroup,
            r#"SELECT
                g.group_id AS "group_id: _",
                pq.group_id AS "pq_group_id: _",
                identity_link_wrapper_key AS "identity_link_wrapper_key: _",
                g.group_state_ear_key AS "group_state_ear_key: _",
                pending_diff AS "pending_diff: _",
                room_state AS "room_state: _",
                g.self_updated_at AS "self_updated_at: _",
                pq.self_updated_at AS "pq_self_updated_at: _",
                g.pending_commit_failed AS "pending_commit_failed: _"
            FROM "group" g
            LEFT JOIN pq_group pq ON pq.t_group_id = g.group_id
            WHERE g.group_id = ?
            "#,
            group_id
        )
        .fetch_optional(connection.as_mut())
        .await?;
        Self::finish_load(sql_group, connection).await
    }

    /// Same as [`Self::load()`], but load the group via the corresponding chat.
    pub(crate) async fn load_with_chat_id(
        mut connection: impl ReadConnection,
        chat_id: ChatId,
    ) -> sqlx::Result<Option<Self>> {
        let sql_group = query_as!(
            SqlGroup,
            r#"SELECT
                g.group_id AS "group_id: _",
                pq.group_id AS "pq_group_id: _",
                identity_link_wrapper_key AS "identity_link_wrapper_key: _",
                g.group_state_ear_key AS "group_state_ear_key: _",
                pending_diff AS "pending_diff: _",
                room_state AS "room_state: _",
                g.self_updated_at AS "self_updated_at: _",
                pq.self_updated_at AS "pq_self_updated_at: _",
                g.pending_commit_failed AS "pending_commit_failed: _"
            FROM "group" g
            INNER JOIN chat c ON c.group_id = g.group_id
            LEFT JOIN pq_group pq ON pq.t_group_id = g.group_id
            WHERE c.chat_id = ?
            "#,
            chat_id
        )
        .fetch_optional(connection.as_mut())
        .await?;
        Self::finish_load(sql_group, connection).await
    }

    /// Same as [`Self::load()`], but load the group via the connection chat of the given user.
    pub(crate) async fn load_by_connection_user_id(
        mut connection: impl ReadConnection,
        user_id: &UserId,
    ) -> sqlx::Result<Option<Self>> {
        let user_uuid = user_id.uuid();
        let user_domain = user_id.domain();
        let sql_group = query_as!(
            SqlGroup,
            r#"SELECT
                g.group_id AS "group_id: _",
                pq.group_id AS "pq_group_id: _",
                g.identity_link_wrapper_key AS "identity_link_wrapper_key: _",
                g.group_state_ear_key AS "group_state_ear_key: _",
                g.pending_diff AS "pending_diff: _",
                g.room_state AS "room_state: _",
                g.self_updated_at AS "self_updated_at: _",
                pq.self_updated_at AS "pq_self_updated_at: _",
                g.pending_commit_failed AS "pending_commit_failed: _"
            FROM "group" g
            INNER JOIN chat c ON c.group_id = g.group_id
            LEFT JOIN pq_group pq ON pq.t_group_id = g.group_id
            WHERE c.connection_user_uuid = ? AND c.connection_user_domain = ?
            "#,
            user_uuid,
            user_domain,
        )
        .fetch_optional(connection.as_mut())
        .await?;
        Self::finish_load(sql_group, connection).await
    }

    /// Stores a group update.
    ///
    /// The parameter `self_updated_at` specifies whether the key material of the current user was
    /// updated in the group and if so, at what time.
    pub(crate) async fn store_update(
        &mut self,
        mut connection: impl WriteConnection,
        self_updated_at: Option<TimeStamp>,
        pq_self_updated_at: Option<TimeStamp>,
    ) -> sqlx::Result<()> {
        let group_id = GroupIdRefWrapper::from(self.group_id());
        let pending_diff = self.pending_diff.as_ref().map(BlobEncoded);
        let room_state = BlobEncoded(&self.room_state);
        query!(
            r#"UPDATE "group" SET
                identity_link_wrapper_key = ?,
                group_state_ear_key = ?,
                pending_diff = ?,
                room_state = ?,
                self_updated_at = COALESCE(?, self_updated_at),
                pending_commit_failed = ?
            WHERE group_id = ?"#,
            self.identity_link_wrapper_key,
            self.group_state_ear_key,
            pending_diff,
            room_state,
            self_updated_at,
            self.pending_commit_failed,
            group_id,
        )
        .execute(connection.as_mut())
        .await?;
        if let Some(self_updated_at) = self_updated_at {
            self.self_updated_at = Some(self_updated_at);
        }
        if let Some(pq) = self.pq.as_mut() {
            let pq_group_id = GroupIdRefWrapper::from(pq.group_id());
            query!(
                r#"UPDATE pq_group SET
                    self_updated_at = COALESCE(?, self_updated_at)
                WHERE
                    group_id = ?"#,
                pq_self_updated_at,
                pq_group_id,
            )
            .execute(connection.as_mut())
            .await?;
            if let Some(self_updated_at) = pq_self_updated_at {
                pq.self_updated_at = Some(self_updated_at);
            }
        }
        Ok(())
    }

    pub(crate) async fn store_pending_commit_failed(
        &self,
        mut connection: impl WriteConnection,
    ) -> sqlx::Result<()> {
        let group_id = GroupIdRefWrapper::from(self.group_id());
        query!(
            r#"UPDATE "group" SET pending_commit_failed = ? WHERE group_id = ?"#,
            self.pending_commit_failed,
            group_id,
        )
        .execute(connection.as_mut())
        .await?;
        Ok(())
    }

    pub(crate) async fn delete_from_db(
        txn: &mut WriteDbTransaction<'_>,
        group_id: &GroupId,
    ) -> sqlx::Result<()> {
        let group_id_ref = GroupIdRefWrapper::from(group_id);
        // Skips the OpenMLS storage, which blocks.
        let Some(pq_group_id): Option<Option<GroupIdWrapper>> = query_scalar!(
            r#"SELECT pq.group_id AS "pq_group_id?: _"
            FROM "group" g
            LEFT JOIN pq_group pq ON pq.t_group_id = g.group_id
            WHERE g.group_id = ?"#,
            group_id_ref
        )
        .fetch_optional(txn.as_mut())
        .await?
        else {
            return Ok(());
        };
        delete_mls_group(txn, group_id).await?;
        if let Some(pq_group_id) = pq_group_id {
            delete_mls_group(txn, &pq_group_id.0).await?;
        };
        // This will also cascade delete the pq_group
        query!(r#"DELETE FROM "group" WHERE group_id = ?"#, group_id_ref)
            .execute(txn.as_mut())
            .await?;
        Ok(())
    }

    pub(crate) async fn load_all_group_ids(
        mut connection: impl ReadConnection,
    ) -> sqlx::Result<Vec<GroupId>> {
        struct SqlGroupId {
            group_id: GroupIdWrapper,
        }
        // Nothing goes into a group the DS has not confirmed yet
        let group_ids = query_as!(
            SqlGroupId,
            r#"SELECT group_id AS "group_id: _" FROM "group"
            WHERE group_id NOT IN (SELECT group_id FROM pending_group_creation)"#,
        )
        .fetch_all(connection.as_mut())
        .await?;

        Ok(group_ids
            .into_iter()
            .map(
                |SqlGroupId {
                     group_id: GroupIdWrapper(group_id),
                 }| group_id,
            )
            .collect())
    }

    /// Loads the key material of every group in a single query.
    ///
    /// Skips the self-group and pending creations. Unlike [`Self::load`], it
    /// doesn't reconstruct the MLS state.
    pub(crate) async fn load_all_key_material(
        mut connection: impl ReadConnection,
    ) -> sqlx::Result<Vec<GroupKeyMaterial>> {
        struct SqlKeyMaterial {
            group_id: GroupIdWrapper,
            pq_group_id: Option<GroupIdWrapper>,
            group_state_ear_key: GroupStateEarKey,
            identity_link_wrapper_key: IdentityLinkWrapperKey,
        }

        let self_group_id = OwnClientInfo::load_self_group_id(&mut connection).await?;
        let self_group_id = self_group_id.as_ref().map(GroupIdRefWrapper::from);

        let rows = query_as!(
            SqlKeyMaterial,
            r#"SELECT
                g.group_id AS "group_id: _",
                pq.group_id AS "pq_group_id: _",
                g.group_state_ear_key AS "group_state_ear_key: _",
                identity_link_wrapper_key AS "identity_link_wrapper_key: _"
            FROM "group" g
            LEFT JOIN pq_group pq ON pq.t_group_id = g.group_id
            WHERE g.group_id IS NOT ?
                AND g.group_id NOT IN (SELECT group_id FROM pending_group_creation)
            "#,
            self_group_id,
        )
        .fetch_all(connection.as_mut())
        .await?;

        Ok(rows
            .into_iter()
            .map(|row| GroupKeyMaterial {
                group_id: row.group_id.0,
                pq_group_id: row.pq_group_id.map(|id| id.0),
                group_state_ear_key: row.group_state_ear_key,
                identity_link_wrapper_key: row.identity_link_wrapper_key,
            })
            .collect())
    }

    /// Loads a group's key material and our own leaf index without
    /// reconstructing the MLS state that [`Self::load`] deserializes.
    pub(crate) async fn load_ref(
        mut connection: impl ReadConnection,
        group_id: &GroupId,
    ) -> sqlx::Result<Option<GroupRef>> {
        let group_id = GroupIdRefWrapper::from(group_id);
        let sql_group_ref = query_as!(
            SqlGroupRef,
            r#"SELECT
                g.group_id AS "group_id: _",
                pq.group_id AS "pq_group_id: _",
                g.group_state_ear_key AS "group_state_ear_key: _",
                identity_link_wrapper_key AS "identity_link_wrapper_key: _"
            FROM "group" g
            LEFT JOIN pq_group pq ON pq.t_group_id = g.group_id
            WHERE g.group_id = ?
            "#,
            group_id
        )
        .fetch_optional(connection.as_mut())
        .await?;
        Ok(sql_group_ref.and_then(|sql| sql.finish(connection.as_mut())))
    }

    /// Same as [`Self::load_ref()`], but via the corresponding chat.
    pub(crate) async fn load_ref_with_chat_id(
        mut connection: impl ReadConnection,
        chat_id: ChatId,
    ) -> sqlx::Result<Option<GroupRef>> {
        let sql_group_ref = query_as!(
            SqlGroupRef,
            r#"SELECT
                g.group_id AS "group_id: _",
                pq.group_id AS "pq_group_id: _",
                g.group_state_ear_key AS "group_state_ear_key: _",
                identity_link_wrapper_key AS "identity_link_wrapper_key: _"
            FROM "group" g
            INNER JOIN chat c ON c.group_id = g.group_id
            LEFT JOIN pq_group pq ON pq.t_group_id = g.group_id
            WHERE c.chat_id = ?
            "#,
            chat_id
        )
        .fetch_optional(connection.as_mut())
        .await?;
        Ok(sql_group_ref.and_then(|sql| sql.finish(connection.as_mut())))
    }

    /// Loads a group's room state without reconstructing its MLS state.
    pub(crate) async fn load_room_state(
        executor: impl SqliteExecutor<'_>,
        group_id: &GroupId,
    ) -> sqlx::Result<Option<VerifiedRoomState>> {
        let group_id = GroupIdRefWrapper::from(group_id);
        Ok(query_scalar!(
            r#"SELECT room_state AS "room_state: BlobDecoded<VerifiedRoomState>"
            FROM "group" WHERE group_id = ?"#,
            group_id,
        )
        .fetch_optional(executor)
        .await?
        .map(|BlobDecoded(room_state)| room_state))
    }

    /// Our own leaf index in the given group, read straight from MLS storage
    /// instead of by loading the whole group.
    pub(crate) fn load_own_leaf_index(
        connection: &mut SqliteConnection,
        group_id: &GroupId,
    ) -> Option<LeafNodeIndex> {
        AirOpenMlsProvider::new(connection)
            .storage()
            .own_leaf_index(group_id)
            .inspect_err(|error| error!(%error, ?group_id, "Failed to load own leaf index"))
            .ok()
            .flatten()
    }

    pub(crate) async fn load_participants(
        connection: impl ReadConnection,
        chat_id: ChatId,
    ) -> sqlx::Result<Option<HashSet<UserId>>> {
        Ok(Self::load_participants_many(connection, &[chat_id])
            .await?
            .remove(&chat_id))
    }

    /// The users in the room state of the groups of the chats with the given
    /// ids.
    ///
    /// A chat without a group, or whose room state does not decode, has no
    /// entry.
    pub(crate) async fn load_participants_many(
        mut connection: impl ReadConnection,
        chat_ids: &[ChatId],
    ) -> sqlx::Result<HashMap<ChatId, HashSet<UserId>>> {
        let ids = json_id_set(chat_ids.iter().map(|id| id.uuid.as_bytes()));
        let rows = query!(
            r#"SELECT
                c.chat_id AS "chat_id: ChatId",
                g.room_state
            FROM "group" g
            INNER JOIN chat c ON c.group_id = g.group_id
            WHERE c.chat_id IN (SELECT unhex(value) FROM json_each(?))"#,
            ids,
        )
        .fetch_all(connection.as_mut())
        .await?;
        // Decoded one by one, so that a broken room state only affects its chat
        Ok(rows
            .into_iter()
            .filter_map(|row| {
                let room_state: VerifiedRoomState = PersistenceCodec::from_slice(&row.room_state)
                    .inspect_err(|error| {
                        error!(%error, chat_id = %row.chat_id, "Failed to decode room state");
                    })
                    .ok()?;
                Some((row.chat_id, room_state_users(&room_state)))
            })
            .collect())
    }
}

fn room_state_users(room_state: &VerifiedRoomState) -> HashSet<UserId> {
    room_state
        .users()
        .keys()
        .filter_map(|identity_bytes| {
            let identity = RoomPolicyIdentity::from_bytes(identity_bytes)
                .inspect_err(|error| {
                    warn!(%error, "malformed room state identity");
                })
                .ok()?;
            match identity {
                RoomPolicyIdentity::User(user_id) => Some(user_id),
                RoomPolicyIdentity::Client(_) => None,
            }
        })
        .collect()
}

/// Falls back to purging the stored state without decoding it, so a group
/// whose state no longer decodes can still be deleted.
async fn delete_mls_group(
    txn: &mut WriteDbTransaction<'_>,
    group_id: &GroupId,
) -> sqlx::Result<()> {
    let provider = AirOpenMlsProvider::new(txn.as_mut());
    match MlsGroup::load(provider.storage(), group_id) {
        Ok(Some(mut mls_group)) => mls_group.delete(provider.storage()),
        Ok(None) => Ok(()),
        Err(error @ (sqlx::Error::ColumnDecode { .. } | sqlx::Error::Decode(_))) => {
            warn!(?group_id, %error, "MLS group state does not decode, purging it");
            purge_group_state(txn.as_mut(), group_id).await
        }
        Err(error) => Err(error),
    }
}

struct SqlGroupRef {
    group_id: GroupIdWrapper,
    pq_group_id: Option<GroupIdWrapper>,
    group_state_ear_key: GroupStateEarKey,
    identity_link_wrapper_key: IdentityLinkWrapperKey,
}

impl SqlGroupRef {
    fn finish(self, connection: &mut SqliteConnection) -> Option<GroupRef> {
        let group_id = self.group_id.0;
        let own_index = Group::load_own_leaf_index(connection, &group_id)?;
        Some(GroupRef {
            group_id,
            pq_group_id: self.pq_group_id.map(|GroupIdWrapper(id)| id),
            group_state_ear_key: self.group_state_ear_key,
            identity_link_wrapper_key: self.identity_link_wrapper_key,
            own_index,
        })
    }
}

/// A group's key material and our own leaf index, loaded without its MLS state.
pub(crate) struct GroupRef {
    pub(crate) group_id: GroupId,
    pub(crate) pq_group_id: Option<GroupId>,
    pub(crate) group_state_ear_key: GroupStateEarKey,
    pub(crate) identity_link_wrapper_key: IdentityLinkWrapperKey,
    pub(crate) own_index: LeafNodeIndex,
}

impl GroupRef {
    pub(crate) fn attachment_target(&self) -> DsAttachmentTarget<'_> {
        DsAttachmentTarget::Group {
            group_state_ear_key: &self.group_state_ear_key,
            group_id: &self.group_id,
            sender_index: self.own_index,
        }
    }

    /// Errors if this group (or its PQ counterpart) has a pending commit. Reads
    /// only the group state instead of the whole group.
    pub(crate) fn ensure_clean(&self, connection: &mut SqliteConnection) -> Result<()> {
        for group_id in [Some(&self.group_id), self.pq_group_id.as_ref()]
            .into_iter()
            .flatten()
        {
            let state: Option<MlsGroupState> = AirOpenMlsProvider::new(connection)
                .storage()
                .group_state(group_id)
                .map_err(|error| anyhow!("Failed to load group state: {error}"))?;
            anyhow::ensure!(
                !matches!(state, Some(MlsGroupState::PendingCommit(_))),
                "Room already had a pending commit"
            );
        }
        Ok(())
    }
}

/// A group's key material, loaded without its MLS state.
pub(crate) struct GroupKeyMaterial {
    pub(crate) group_id: GroupId,
    pub(crate) pq_group_id: Option<GroupId>,
    pub(crate) group_state_ear_key: GroupStateEarKey,
    pub(crate) identity_link_wrapper_key: IdentityLinkWrapperKey,
}

impl Group {
    /// Returns the t-group ID for the given PQ group ID, if it exists.
    pub(super) async fn load_group_id_for_pq(
        mut connection: impl ReadConnection,
        pq_group_id: &GroupId,
    ) -> sqlx::Result<Option<GroupId>> {
        let pq_group_id = GroupIdRefWrapper::from(pq_group_id);
        query_scalar!(
            r#"SELECT t_group_id AS "t_group_id: _" FROM pq_group WHERE group_id = ?"#,
            pq_group_id
        )
        .fetch_optional(connection.as_mut())
        .await
        .map(|group_id| group_id.map(|GroupIdWrapper(group_id)| group_id))
    }

    /// Returns true if the group with the given ID is active.
    pub(crate) fn is_active(
        mut connection: impl ReadConnection,
        group_id: &GroupId,
    ) -> sqlx::Result<bool> {
        let provider = AirOpenMlsProvider::new(connection.as_mut());
        let state: Option<MlsGroupState> = provider.storage().group_state(group_id)?;
        Ok(state
            .map(|state| match state {
                MlsGroupState::Operational => true,
                MlsGroupState::Inactive => false,
                MlsGroupState::PendingCommit(_) => true,
            })
            .unwrap_or(false))
    }

    /// Returns true if the last pending commit was marked as failed
    pub(crate) async fn pending_commit_failed(
        mut connection: impl ReadConnection,
        group_id: &GroupId,
    ) -> anyhow::Result<bool> {
        let group_id = GroupIdRefWrapper::from(group_id);
        let pending_commit_failed = query_scalar!(
            r#"SELECT pending_commit_failed as 'p: _' FROM "group" WHERE group_id = ?"#,
            group_id,
        )
        .fetch_optional(connection.as_mut())
        .await?;
        Ok(pending_commit_failed.unwrap_or_default())
    }
}

#[cfg(test)]
mod tests {
    use aircommon::credentials::test_utils::random_user_signing_key;
    use aircommon::{
        credentials::keys::{LeafSigningKeyRef, SelfGroupSigningKey},
        crypto::aead::keys::IdentityLinkWrapperKey,
        identifiers::{QualifiedGroupId, UserId},
    };
    use airprotos::client::group::GroupData;
    use uuid::Uuid;

    use crate::{
        db::access::DbAccess, groups::NewGroupContext, utils::persistence::open_db_in_memory,
    };

    use super::*;

    fn random_group_id() -> GroupId {
        GroupId::from(QualifiedGroupId::new(
            Uuid::new_v4(),
            "example.com".parse().unwrap(),
        ))
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn delete_group_with_undecodable_mls_state() -> anyhow::Result<()> {
        let pool = DbAccess::for_tests(open_db_in_memory().await?);
        let mut connection = pool.write().await?;
        let mut txn = connection.begin().await?;

        let signing_key =
            SelfGroupSigningKey::generate(Uuid::new_v4(), &random_user_signing_key())?;
        let (group, _params) = Group::create_apq_group(
            &mut txn,
            LeafSigningKeyRef::SelfGroup(&signing_key),
            UserId::random("example.com".parse()?),
            IdentityLinkWrapperKey::random()?,
            random_group_id(),
            random_group_id(),
            NewGroupContext::SelfGroup(GroupData::empty()),
            None,
            None,
        )?;
        group.store(&mut txn).await?;

        sqlx::query(
            "UPDATE group_data SET group_data = X'00' WHERE data_type = 'join_group_config'",
        )
        .execute(txn.as_mut())
        .await?;

        let pq_group_id = group.pq_group_id().expect("APQ group without PQ group");
        Group::delete_from_db(&mut txn, group.group_id()).await?;

        assert!(Group::load(&mut txn, group.group_id()).await?.is_none());
        let provider = AirOpenMlsProvider::new(txn.as_mut());
        for group_id in [group.group_id(), &pq_group_id] {
            assert!(MlsGroup::load(provider.storage(), group_id)?.is_none());
        }

        Ok(())
    }
}
