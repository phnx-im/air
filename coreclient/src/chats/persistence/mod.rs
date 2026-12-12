// SPDX-FileCopyrightText: 2023 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

mod delete;
mod mute;

use std::collections::HashMap;

use aircommon::identifiers::{Fqdn, MimiId, UserId, Username};
use chrono::{DateTime, Utc};
use mimi_content::MessageStatus;
use openmls::group::GroupId;
use sqlx::{Database, Sqlite, Type, query, query_as, query_scalar};
use tokio_stream::StreamExt;
use tracing::info;
use uuid::Uuid;

use crate::{
    Chat, ChatAttributes, ChatId, ChatStatus, ChatType, MessageId,
    chats::ChatMuted,
    db::{
        access::{
            ReadConnection, ReadTransaction, WriteConnection, WriteDbTransaction, WriteTransaction,
        },
        id_set::json_id_set,
    },
    outbound_service::resync::ResyncStatus,
    utils::persistence::GroupIdWrapper,
};

use super::{InactiveChat, UnreadCounts};

pub(crate) use delete::*;
pub(crate) use mute::*;

/// State of a chat's group, see [`ChatSummary`](crate::ChatSummary).
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct ChatGroupFlags {
    pub(crate) is_apq: bool,
    pub(crate) pending_commit_failed: bool,
    pub(crate) resync_failed: bool,
    pub(crate) is_self_chat: bool,
}

/// The `chat.status` column.
///
/// This is the chat's own state only. [`ChatStatus::Blocked`] has no
/// counterpart here, because blocking is a property of the connection user and
/// is derived from `blocked_contact`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, sqlx::Decode, sqlx::Encode)]
#[repr(u8)]
pub(super) enum SqlChatStatus {
    Pending = 0,
    Active = 1,
    Inactive = 2,
}

impl Type<Sqlite> for SqlChatStatus {
    fn type_info() -> <Sqlite as Database>::TypeInfo {
        <u32 as Type<Sqlite>>::type_info()
    }
}

struct SqlChat {
    chat_id: ChatId,
    chat_title: String,
    chat_picture: Option<Vec<u8>>,
    group_id: GroupIdWrapper,
    last_read: DateTime<Utc>,
    last_message_at: Option<DateTime<Utc>>,
    connection_user_uuid: Option<Uuid>,
    connection_user_domain: Option<Fqdn>,
    connection_user_handle: Option<Username>,
    is_confirmed_connection: bool,
    status: SqlChatStatus,
    is_blocked: bool,
    is_incoming: bool,
    muted_until: Option<DateTime<Utc>>,
    notified_until: Option<DateTime<Utc>>,
}

impl SqlChat {
    fn convert(self, past_members: Vec<SqlPastMember>) -> Option<Chat> {
        let Self {
            chat_id,
            chat_title: title,
            chat_picture: picture,
            group_id: GroupIdWrapper(group_id),
            last_read,
            last_message_at,
            connection_user_uuid,
            connection_user_domain,
            connection_user_handle,
            is_confirmed_connection,
            status: sql_status,
            is_blocked,
            is_incoming,
            muted_until,
            notified_until,
        } = self;

        let chat_type = match (
            connection_user_uuid,
            connection_user_domain,
            connection_user_handle,
        ) {
            (Some(user_uuid), Some(domain), _) => {
                let connection_user_id = UserId::new(user_uuid, domain);
                if is_confirmed_connection {
                    ChatType::Connection(connection_user_id)
                } else if is_incoming {
                    ChatType::PendingConnection(connection_user_id)
                } else {
                    ChatType::TargetedMessageConnection(connection_user_id)
                }
            }
            (None, None, Some(username)) => ChatType::HandleConnection(username),
            _ => ChatType::Group(ChatAttributes { title, picture }),
        };

        let status = match (sql_status, is_blocked) {
            (_, true) => ChatStatus::Blocked,
            (SqlChatStatus::Pending, false) => ChatStatus::Pending,
            (SqlChatStatus::Active, false) => ChatStatus::Active,
            (SqlChatStatus::Inactive, false) => ChatStatus::Inactive(InactiveChat::new(
                past_members.into_iter().map(From::from).collect(),
            )),
        };

        let muted_until = muted_until.map(ChatMuted::from);

        Some(Chat {
            id: chat_id,
            group_id,
            last_read,
            last_message_at,
            status,
            chat_type,
            muted_until,
            notified_until,
        })
    }

    async fn load_past_members(
        &self,
        connection: impl ReadConnection,
    ) -> sqlx::Result<Vec<SqlPastMember>> {
        if self.status != SqlChatStatus::Inactive {
            return Ok(Vec::new());
        }
        Chat::load_past_members(connection, self.chat_id).await
    }
}

struct SqlPastMember {
    member_user_uuid: Uuid,
    member_user_domain: Fqdn,
}

impl From<SqlPastMember> for UserId {
    fn from(
        SqlPastMember {
            member_user_uuid,
            member_user_domain,
        }: SqlPastMember,
    ) -> Self {
        UserId::new(member_user_uuid, member_user_domain)
    }
}

impl ChatId {
    pub(crate) async fn load_from_group_id(
        mut connection: impl ReadConnection,
        group_id: &GroupId,
    ) -> sqlx::Result<Option<ChatId>> {
        let group_id = group_id.as_slice();
        query_scalar!(
            r#"SELECT chat_id AS "chat_id: _" FROM chat WHERE group_id = ?"#,
            group_id,
        )
        .fetch_optional(connection.as_mut())
        .await
    }
}

impl Chat {
    pub(crate) async fn load_group_id(
        mut connection: impl ReadConnection,
        chat_id: ChatId,
    ) -> sqlx::Result<Option<GroupId>> {
        query_scalar!(
            r#"SELECT group_id AS "group_id: GroupIdWrapper" FROM chat WHERE chat_id = ?"#,
            chat_id,
        )
        .fetch_optional(connection.as_mut())
        .await
        .map(|group_id| group_id.map(GroupId::from))
    }

    /// Creates a new chat with the given id.
    ///
    /// On conflict, the chat is **not** removed but updated.
    pub(crate) async fn store(&self, mut connection: impl WriteConnection) -> sqlx::Result<()> {
        let title = self.attributes().map(|attrs| attrs.title());
        info!(id =% self.id, "Storing chat");
        let title = title.unwrap_or_default();
        let picture = self
            .attributes()
            .map(|attrs| attrs.picture())
            .unwrap_or_default();
        let group_id = self.group_id.as_slice();
        let (status, past_members) = match self.status() {
            ChatStatus::Pending => (SqlChatStatus::Pending, Vec::new()),
            ChatStatus::Inactive(inactive_chat) => (
                SqlChatStatus::Inactive,
                inactive_chat.past_members().to_vec(),
            ),
            ChatStatus::Active => (SqlChatStatus::Active, Vec::new()),
            // Blocking is not stored in this column.
            ChatStatus::Blocked => (SqlChatStatus::Inactive, Vec::new()),
        };
        let (
            is_confirmed_connection,
            is_incoming,
            connection_user_uuid,
            connection_user_domain,
            connection_user_handle,
        ) = match self.chat_type() {
            ChatType::HandleConnection(username) => (false, false, None, None, Some(username)),
            ChatType::Connection(user_id) => (
                true,
                false,
                Some(user_id.uuid()),
                Some(user_id.domain().clone()),
                None,
            ),
            ChatType::Group(_) => (true, false, None, None, None),
            ChatType::TargetedMessageConnection(user_id) => (
                false,
                false,
                Some(user_id.uuid()),
                Some(user_id.domain().clone()),
                None,
            ),
            ChatType::PendingConnection(user_id) => (
                false,
                true,
                Some(user_id.uuid()),
                Some(user_id.domain().clone()),
                None,
            ),
        };
        query!(
            "INSERT INTO chat (
                chat_id,
                chat_title,
                chat_picture,
                group_id,
                last_read,
                connection_user_uuid,
                connection_user_domain,
                connection_user_handle,
                is_confirmed_connection,
                status,
                is_incoming
            )
            VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
            ON CONFLICT(chat_id) DO UPDATE SET
                chat_title = excluded.chat_title,
                chat_picture = excluded.chat_picture,
                group_id = excluded.group_id,
                last_read = excluded.last_read,
                connection_user_uuid = excluded.connection_user_uuid,
                connection_user_domain = excluded.connection_user_domain,
                connection_user_handle = excluded.connection_user_handle,
                is_confirmed_connection = excluded.is_confirmed_connection,
                status = excluded.status,
                is_incoming = excluded.is_incoming",
            self.id,
            title,
            picture,
            group_id,
            self.last_read,
            connection_user_uuid,
            connection_user_domain,
            connection_user_handle,
            is_confirmed_connection,
            status,
            is_incoming,
        )
        .execute(connection.as_mut())
        .await?;

        for member in past_members {
            let (uuid, domain) = member.into_parts();
            query!(
                "INSERT OR IGNORE INTO chat_past_member (
                    chat_id,
                    member_user_uuid,
                    member_user_domain
                )
                VALUES (?, ?, ?)",
                self.id,
                uuid,
                domain,
            )
            .execute(connection.as_mut())
            .await?;
        }

        connection.notifier().add(self.id);
        Ok(())
    }

    pub(crate) async fn load(
        mut txn: impl ReadTransaction,
        chat_id: &ChatId,
    ) -> sqlx::Result<Option<Chat>> {
        let chat = query_as!(
            SqlChat,
            r#"SELECT
                chat_id AS "chat_id: _",
                chat_title,
                chat_picture,
                group_id AS "group_id: _",
                last_read AS "last_read: _",
                (SELECT timestamp FROM message
                    WHERE chat_id = chat.chat_id
                    ORDER BY timestamp DESC
                    LIMIT 1
                ) AS "last_message_at: _",
                connection_user_uuid AS "connection_user_uuid: _",
                connection_user_domain AS "connection_user_domain: _",
                connection_user_handle AS "connection_user_handle: _",
                is_confirmed_connection,
                status AS "status: _",
                is_incoming,
                blocked_contact.user_uuid IS NOT NULL AS "is_blocked!: _",
                muted_until AS "muted_until: _",
                notified_until AS "notified_until: _"
            FROM chat
            LEFT JOIN blocked_contact ON blocked_contact.user_uuid = chat.connection_user_uuid
                AND blocked_contact.user_domain = chat.connection_user_domain
            WHERE chat_id = ?"#,
            chat_id
        )
        .fetch_optional(txn.as_mut())
        .await?;
        let Some(chat) = chat else {
            return Ok(None);
        };
        let members = chat.load_past_members(txn).await?;
        Ok(chat.convert(members))
    }

    /// Loads the chats with the given ids, in no particular order.
    ///
    /// Leaves `last_message_at` unset, since callers load the last message
    /// anyway.
    pub(crate) async fn load_many(
        mut connection: impl ReadConnection,
        chat_ids: &[ChatId],
    ) -> sqlx::Result<Vec<Chat>> {
        let ids = json_id_set(chat_ids.iter().map(|id| id.uuid.as_bytes()));
        let chats = query_as!(
            SqlChat,
            r#"SELECT
                chat_id AS "chat_id: _",
                chat_title,
                chat_picture,
                group_id AS "group_id: _",
                last_read AS "last_read: _",
                NULL AS "last_message_at: _",
                connection_user_uuid AS "connection_user_uuid: _",
                connection_user_domain AS "connection_user_domain: _",
                connection_user_handle AS "connection_user_handle: _",
                is_confirmed_connection,
                status AS "status: _",
                is_incoming,
                blocked_contact.user_uuid IS NOT NULL AS "is_blocked!: _",
                muted_until AS "muted_until: _",
                notified_until AS "notified_until: _"
            FROM chat
            LEFT JOIN blocked_contact ON blocked_contact.user_uuid = chat.connection_user_uuid
                AND blocked_contact.user_domain = chat.connection_user_domain
            WHERE chat_id IN (SELECT unhex(value) FROM json_each(?))"#,
            ids
        )
        .fetch_all(connection.as_mut())
        .await?;

        let mut past_members: HashMap<ChatId, Vec<SqlPastMember>> = HashMap::new();
        if chats
            .iter()
            .any(|chat| chat.status == SqlChatStatus::Inactive)
        {
            let rows = query!(
                r#"SELECT
                    chat_id AS "chat_id: ChatId",
                    member_user_uuid AS "member_user_uuid: Uuid",
                    member_user_domain AS "member_user_domain: Fqdn"
                FROM chat_past_member
                WHERE chat_id IN (SELECT unhex(value) FROM json_each(?))"#,
                ids
            )
            .fetch_all(connection.as_mut())
            .await?;
            for row in rows {
                past_members
                    .entry(row.chat_id)
                    .or_default()
                    .push(SqlPastMember {
                        member_user_uuid: row.member_user_uuid,
                        member_user_domain: row.member_user_domain,
                    });
            }
            // make the order deterministic, as in `load_past_members`
            for members in past_members.values_mut() {
                members.sort_unstable_by(|a, b| {
                    a.member_user_uuid
                        .cmp(&b.member_user_uuid)
                        .then(a.member_user_domain.cmp(&b.member_user_domain))
                });
            }
        }

        Ok(chats
            .into_iter()
            .filter_map(|chat| {
                let members = if chat.status == SqlChatStatus::Inactive {
                    past_members.remove(&chat.chat_id).unwrap_or_default()
                } else {
                    Vec::new()
                };
                chat.convert(members)
            })
            .collect())
    }

    /// The unread counts of the chats with the given ids.
    ///
    /// A chat without unread messages has no entry.
    pub(crate) async fn unread_counts_many(
        mut connection: impl ReadConnection,
        chat_ids: &[ChatId],
        own_user: &UserId,
    ) -> sqlx::Result<HashMap<ChatId, UnreadCounts>> {
        let ids = json_id_set(chat_ids.iter().map(|id| id.uuid.as_bytes()));
        let excluded_status: u8 = MessageStatus::Deleted.into();
        let (our_user_uuid, our_user_domain) = own_user.clone().into_parts();
        // Deleted messages and messages sent by another device of ours do not
        // count. The announcements of an incoming contact request do.
        let rows = query!(
            r#"SELECT
                m.chat_id AS "chat_id: ChatId",
                COALESCE(SUM(
                    m.sender_user_uuid IS NOT NULL
                    AND m.sender_user_domain IS NOT NULL
                    AND (m.sender_user_uuid != ?3 OR m.sender_user_domain != ?4)
                ), 0) AS "messages!: u32",
                COALESCE(SUM(
                    CASE WHEN m.sender_user_uuid IS NOT NULL
                        AND m.sender_user_domain IS NOT NULL
                        AND (m.sender_user_uuid != ?3 OR m.sender_user_domain != ?4)
                    THEN m.mentions_me ELSE 0 END
                ), 0) AS "mentions!: u32",
                COALESCE(SUM(
                    m.sender_user_uuid IS NULL
                    AND c.is_incoming
                    AND NOT c.is_confirmed_connection
                    AND c.status = ?5
                ), 0) AS "announcements!: u32"
            FROM message m
            INNER JOIN chat c ON c.chat_id = m.chat_id
            WHERE m.chat_id IN (SELECT unhex(value) FROM json_each(?1))
                AND m.status != ?2
                AND m.timestamp > c.last_read
            GROUP BY m.chat_id"#,
            ids,
            excluded_status,
            our_user_uuid,
            our_user_domain,
            SqlChatStatus::Active,
        )
        .fetch_all(connection.as_mut())
        .await?;
        Ok(rows
            .into_iter()
            .map(|row| {
                let messages = row.messages + row.announcements;
                let counts = UnreadCounts {
                    messages: messages.try_into().expect("usize overflow"),
                    mentions: row.mentions.try_into().expect("usize overflow"),
                };
                (row.chat_id, counts)
            })
            .collect())
    }

    /// State of the groups of the chats with the given ids.
    ///
    /// A chat that does not exist has no entry.
    pub(crate) async fn group_flags_many(
        mut connection: impl ReadConnection,
        chat_ids: &[ChatId],
    ) -> sqlx::Result<HashMap<ChatId, ChatGroupFlags>> {
        let ids = json_id_set(chat_ids.iter().map(|id| id.uuid.as_bytes()));
        let rows = query!(
            r#"SELECT
                c.chat_id AS "chat_id: ChatId",
                (g.group_id IS NOT NULL AND EXISTS(
                    SELECT 1 FROM pq_group pq WHERE pq.t_group_id = g.group_id
                )) AS "is_apq!: bool",
                COALESCE(g.pending_commit_failed, FALSE) AS "pending_commit_failed!: bool",
                EXISTS(
                    SELECT 1 FROM resync_queue r WHERE r.group_id = c.group_id AND r.status = ?2
                ) AS "resync_failed!: bool",
                EXISTS(
                    SELECT 1 FROM own_client_info o WHERE o.self_group_id = c.group_id
                ) AS "is_self_chat!: bool"
            FROM chat c
            LEFT JOIN "group" g ON g.group_id = c.group_id
            WHERE c.chat_id IN (SELECT unhex(value) FROM json_each(?1))"#,
            ids,
            ResyncStatus::Failed,
        )
        .fetch_all(connection.as_mut())
        .await?;
        Ok(rows
            .into_iter()
            .map(|row| {
                let flags = ChatGroupFlags {
                    is_apq: row.is_apq,
                    pending_commit_failed: row.pending_commit_failed,
                    resync_failed: row.resync_failed,
                    is_self_chat: row.is_self_chat,
                };
                (row.chat_id, flags)
            })
            .collect())
    }

    pub(crate) async fn load_ordered_ids(
        mut connection: impl ReadConnection,
    ) -> sqlx::Result<Vec<ChatId>> {
        // Note: Sqlite considers NULL values as the smallest value.
        // Note: A draft is empty <=> trimmed text is empty AND editing_id is null.
        query_scalar!(
            r#"SELECT
                c.chat_id AS "chat_id: _"
            FROM chat c
            LEFT OUTER JOIN message_draft d ON
                d.chat_id = c.chat_id AND
                d.is_committed = TRUE AND
                NOT (TRIM(d.message) = '' AND d.editing_id IS NULL) AND
                c.status = ? AND
                NOT EXISTS (
                    SELECT 1
                    FROM blocked_contact b
                    WHERE b.user_uuid = c.connection_user_uuid
                        AND b.user_domain = c.connection_user_domain
                )
            ORDER BY
                d.updated_at DESC,
                (SELECT timestamp
                    FROM message
                    WHERE chat_id = c.chat_id
                    ORDER BY timestamp DESC
                    LIMIT 1
                ) DESC,
                c.chat_id
            "#,
            SqlChatStatus::Active,
        )
        .fetch_all(connection.as_mut())
        .await
    }

    /// Load chat ids for self-update
    ///
    /// Returns all chat ids that have a group attached with `self_updated_at` < `until_due_at`
    /// ordered by `self_updated_at`. Inactive chats are excluded.
    pub(crate) async fn load_ids_for_self_update(
        mut connection: impl ReadConnection,
        until_due_at: DateTime<Utc>,
    ) -> sqlx::Result<Vec<ChatId>> {
        query_scalar!(
            r#"SELECT
                c.chat_id AS "chat_id: _"
            FROM chat c
            INNER JOIN "group" g ON g.group_id = c.group_id
            WHERE (g.self_updated_at IS NULL OR g.self_updated_at < ?1 OR g.pending_commit_failed IS TRUE)
                AND c.status = ?2
            ORDER BY g.self_updated_at ASC"#,
            until_due_at as _,
            SqlChatStatus::Active,
        )
        .fetch_all(connection.as_mut())
        .await
    }

    /// Loads the ids of all chats with a group, except inactive and blocked
    /// chats.
    pub(crate) async fn load_ids_for_profile_update(
        mut connection: impl ReadConnection,
    ) -> sqlx::Result<Vec<ChatId>> {
        query_scalar!(
            r#"SELECT
                c.chat_id AS "chat_id: _"
            FROM chat c
            INNER JOIN "group" g ON g.group_id = c.group_id
            LEFT JOIN blocked_contact b ON b.user_uuid = c.connection_user_uuid
                AND b.user_domain = c.connection_user_domain
            WHERE c.status != ?1
                AND b.user_uuid IS NULL"#,
            SqlChatStatus::Inactive,
        )
        .fetch_all(connection.as_mut())
        .await
    }

    /// Loads the ids of the active chats of outgoing requests whose oldest
    /// message is at or before `sent_until`.
    pub(crate) async fn load_open_outgoing_request_ids(
        mut connection: impl ReadConnection,
        sent_until: DateTime<Utc>,
    ) -> sqlx::Result<Vec<ChatId>> {
        query_scalar!(
            r#"SELECT
                c.chat_id AS "chat_id: _"
            FROM chat c
            WHERE (c.connection_user_handle IS NOT NULL
                    OR (c.connection_user_uuid IS NOT NULL
                        AND c.is_confirmed_connection = 0
                        AND c.is_incoming = 0))
                AND c.status = ?1
                AND (SELECT MIN(m.timestamp) FROM message m WHERE m.chat_id = c.chat_id) <= ?2"#,
            SqlChatStatus::Active,
            sent_until,
        )
        .fetch_all(connection.as_mut())
        .await
    }

    /// Loads the ids of the inactive chats of incoming and outgoing requests.
    pub(crate) async fn load_closed_request_ids(
        mut connection: impl ReadConnection,
    ) -> sqlx::Result<Vec<ChatId>> {
        query_scalar!(
            r#"SELECT
                chat_id AS "chat_id: _"
            FROM chat
            WHERE (connection_user_handle IS NOT NULL
                    OR (connection_user_uuid IS NOT NULL AND is_confirmed_connection = 0))
                AND status = ?"#,
            SqlChatStatus::Inactive,
        )
        .fetch_all(connection.as_mut())
        .await
    }

    pub(crate) async fn load_by_group_id(
        mut txn: impl ReadTransaction,
        group_id: &GroupId,
    ) -> sqlx::Result<Option<Chat>> {
        let group_id = group_id.as_slice();
        let chat = query_as!(
            SqlChat,
            r#"SELECT
                chat_id AS "chat_id: _",
                chat_title,
                chat_picture,
                group_id AS "group_id: _",
                last_read AS "last_read: _",
                (SELECT timestamp FROM message
                    WHERE chat_id = chat.chat_id
                    ORDER BY timestamp DESC
                    LIMIT 1
                ) AS "last_message_at: _",
                connection_user_uuid AS "connection_user_uuid: _",
                connection_user_domain AS "connection_user_domain: _",
                connection_user_handle AS "connection_user_handle: _",
                is_confirmed_connection,
                status AS "status: _",
                is_incoming,
                blocked_contact.user_uuid IS NOT NULL AS "is_blocked!: _",
                muted_until AS "muted_until: _",
                notified_until AS "notified_until: _"
            FROM chat
                LEFT JOIN blocked_contact
                ON blocked_contact.user_uuid = chat.connection_user_uuid
                AND blocked_contact.user_domain = chat.connection_user_domain
            WHERE group_id = ?"#,
            group_id
        )
        .fetch_optional(txn.as_mut())
        .await?;
        let Some(chat) = chat else {
            return Ok(None);
        };
        let members = chat.load_past_members(txn).await?;
        Ok(chat.convert(members))
    }

    pub(crate) async fn update_picture(
        mut connection: impl WriteConnection,
        chat_id: ChatId,
        chat_picture: Option<&[u8]>,
    ) -> sqlx::Result<()> {
        query!(
            "UPDATE chat SET chat_picture = ? WHERE chat_id = ?",
            chat_picture,
            chat_id,
        )
        .execute(connection.as_mut())
        .await?;
        connection.notifier().update(chat_id);
        Ok(())
    }

    pub(crate) async fn update_title(
        mut connection: impl WriteConnection,
        chat_id: ChatId,
        chat_title: &str,
    ) -> sqlx::Result<()> {
        query!(
            "UPDATE chat SET chat_title = ? WHERE chat_id = ?",
            chat_title,
            chat_id,
        )
        .execute(connection.as_mut())
        .await?;
        connection.notifier().update(chat_id);
        Ok(())
    }

    pub(crate) async fn update_status(
        mut transaction: impl WriteTransaction,
        chat_id: ChatId,
        status: &ChatStatus,
    ) -> sqlx::Result<()> {
        let sql_status = match status {
            ChatStatus::Pending => Some(SqlChatStatus::Pending),
            ChatStatus::Inactive(_) => Some(SqlChatStatus::Inactive),
            ChatStatus::Active => Some(SqlChatStatus::Active),
            // This status is a no-op, it is derived from `blocked_contact`
            ChatStatus::Blocked => None,
        };
        if let Some(sql_status) = sql_status {
            query!(
                "UPDATE chat SET status = ? WHERE chat_id = ?",
                sql_status,
                chat_id,
            )
            .execute(transaction.as_mut())
            .await?;
        }
        if let ChatStatus::Inactive(inactive) = status {
            query!("DELETE FROM chat_past_member WHERE chat_id = ?", chat_id,)
                .execute(transaction.as_mut())
                .await?;
            for member in inactive.past_members() {
                let uuid = member.uuid();
                let domain = member.domain();
                query!(
                    "INSERT OR IGNORE INTO chat_past_member (
                        chat_id,
                        member_user_uuid,
                        member_user_domain
                    )
                    VALUES (?, ?, ?)",
                    chat_id,
                    uuid,
                    domain,
                )
                .execute(transaction.as_mut())
                .await?;
            }
        }
        transaction.notifier().update(chat_id);
        Ok(())
    }

    pub(crate) async fn delete(
        mut connection: impl WriteConnection,
        chat_id: ChatId,
    ) -> sqlx::Result<()> {
        query!("DELETE FROM chat WHERE chat_id = ?", chat_id)
            .execute(connection.as_mut())
            .await?;
        connection.notifier().remove(chat_id);
        Ok(())
    }

    /// Set the `last_read` marker of all chats with the given
    /// [`chatId`]s to the given timestamps. This is used to mark all
    /// messages up to this timestamp as read.
    pub(crate) async fn mark_as_read(
        txn: &mut WriteDbTransaction<'_>,
        mark_as_read_data: impl IntoIterator<Item = (ChatId, DateTime<Utc>)>,
    ) -> sqlx::Result<()> {
        for (chat_id, timestamp) in mark_as_read_data {
            let unread_messages: Vec<MessageId> = query_scalar!(
                r#"SELECT
                    message_id AS "message_id: _"
                FROM message
                INNER JOIN chat c ON c.chat_id = ?1
                WHERE message.chat_id = ?1 AND timestamp > c.last_read AND timestamp <= ?2"#,
                chat_id,
                timestamp,
            )
            .fetch_all(txn.as_mut())
            .await?;

            for message_id in unread_messages {
                txn.notifier().update(message_id);
            }

            let updated = query!(
                "UPDATE chat
                SET last_read = ?1
                WHERE chat_id = ?2 AND last_read < ?1",
                timestamp,
                chat_id,
            )
            .execute(txn.as_mut())
            .await?;
            if updated.rows_affected() == 1 {
                txn.notifier().update(chat_id);
            }
        }
        Ok(())
    }

    /// Mark all messages in the chat as read until including the given message id.
    ///
    /// Also advances the chat's `notified_until` watermark over all currently stored entries
    /// (messages and reactions), so that already-seen content does not resurface in a later
    /// notification rebuild.
    ///
    /// Returns whether the chat was marked as read and the mimi ids of the messages that
    /// were marked as read.
    pub(crate) async fn mark_as_read_until_message_id(
        txn: &mut WriteDbTransaction<'_>,
        chat_id: ChatId,
        until_message_id: MessageId,
        own_user: &UserId,
    ) -> sqlx::Result<(bool, Vec<(MessageId, MimiId)>)> {
        let (our_user_uuid, our_user_domain) = own_user.clone().into_parts();

        let timestamp: Option<DateTime<Utc>> = query_scalar!(
            r#"SELECT
                timestamp AS "timestamp: _"
            FROM message WHERE message_id = ?"#,
            until_message_id
        )
        .fetch_optional(txn.as_mut())
        .await?;

        let Some(timestamp) = timestamp else {
            return Ok((false, Vec::new()));
        };

        let old_timestamp = query!(
            "SELECT last_read FROM chat
            WHERE chat_id = ?",
            chat_id,
        )
        .fetch_one(txn.as_mut())
        .await?
        .last_read;

        struct Record {
            message_id: MessageId,
            mimi_id: MimiId,
        }

        let unread_status: u8 = MessageStatus::Unread.into();
        let delivered_status: u8 = MessageStatus::Delivered.into();
        let deleted_status: u8 = MessageStatus::Deleted.into();
        // A deleted message has nothing left to report on, and the report would
        // overwrite the sender's own deleted row.
        let mut new_marked_as_read: Vec<(MessageId, MimiId)> = query_as!(
            Record,
            r#"SELECT
                m.message_id AS "message_id: _",
                m.mimi_id AS "mimi_id!: _"
            FROM message m
            LEFT JOIN message_status s
                ON s.message_id = m.message_id
                AND s.sender_user_uuid = ?3
                AND s.sender_user_domain = ?4
            WHERE chat_id = ?1
                AND m.timestamp > ?2 AND m.timestamp <= ?7
                AND (m.sender_user_uuid != ?3 OR m.sender_user_domain != ?4)
                AND mimi_id IS NOT NULL
                AND m.status != ?8
                AND (s.status IS NULL OR s.status = ?5 OR s.status = ?6)"#,
            chat_id,
            old_timestamp,
            our_user_uuid,
            our_user_domain,
            unread_status,
            delivered_status,
            timestamp,
            deleted_status,
        )
        .fetch(txn.as_mut())
        .map(|record| record.map(|record| (record.message_id, record.mimi_id)))
        .collect::<sqlx::Result<Vec<_>>>()
        .await?;

        // Separate query for contact requests
        let read_announcements: Vec<(MessageId, MimiId)> = query_as!(
            Record,
            r#"SELECT
                m.message_id AS "message_id: _",
                m.mimi_id AS "mimi_id!: _"
            FROM message m
            INNER JOIN chat c
                ON c.chat_id = m.chat_id
            LEFT JOIN message_status s
                ON s.message_id = m.message_id
                AND s.sender_user_uuid = ?3
                AND s.sender_user_domain = ?4
            WHERE m.chat_id = ?1
                AND m.timestamp > ?2 AND m.timestamp <= ?7
                AND m.sender_user_uuid IS NULL
                AND m.mimi_id IS NOT NULL
                AND m.status != ?8
                AND (s.status IS NULL OR s.status = ?5 OR s.status = ?6)
                AND c.is_incoming
                AND NOT c.is_confirmed_connection
                AND c.status = ?9"#,
            chat_id,
            old_timestamp,
            our_user_uuid,
            our_user_domain,
            unread_status,
            delivered_status,
            timestamp,
            deleted_status,
            SqlChatStatus::Active,
        )
        .fetch(txn.as_mut())
        .map(|record| record.map(|record| (record.message_id, record.mimi_id)))
        .collect::<sqlx::Result<Vec<_>>>()
        .await?;
        new_marked_as_read.extend(read_announcements);

        let updated = query!(
            "UPDATE chat SET last_read = ?1
            WHERE chat_id = ?2 AND last_read < ?1",
            timestamp,
            chat_id,
        )
        .execute(txn.as_mut())
        .await?;

        // Also advance the notification watermark: opening the chat shows everything currently in
        // it, including reactions, whose `created_at` can be newer than the newest read message.
        // Done even if `last_read` did not move (e.g. only a reaction arrived).
        let newest_reaction: Option<DateTime<Utc>> = query_scalar!(
            r#"SELECT MAX(created_at) AS "max_created_at: _"
            FROM reaction r
            JOIN message m ON m.mimi_id = r.target_mimi_id
            WHERE r.chat_id = ?1 AND m.timestamp <= ?2
            "#,
            chat_id,
            timestamp,
        )
        .fetch_one(txn.as_mut())
        .await?;
        let notified_until =
            newest_reaction.map_or(timestamp, |created_at| created_at.max(timestamp));
        Self::set_notified_until(&mut *txn, chat_id, notified_until).await?;

        let marked_as_read = updated.rows_affected() == 1;
        if marked_as_read {
            txn.notifier().update(chat_id);
        }
        Ok((marked_as_read, new_marked_as_read))
    }

    pub(crate) async fn global_unread_message_count(
        mut connection: impl ReadConnection,
        own_user: &UserId,
    ) -> sqlx::Result<usize> {
        // We exclude deleted messages, messages from muted chats and messages
        // sent by another device of ours. Messages mentioning the local user
        // count even in muted chats. A second query counts them, which lets
        // SQLite skip muted chats in the first query and use the partial
        // mentions index in the second. A message mentioning us is never our
        // own.
        let excluded_status: u8 = MessageStatus::Deleted.into();
        let now = Utc::now();
        let (our_user_uuid, our_user_domain) = own_user.clone().into_parts();
        let messages = query_scalar!(
            r#"SELECT
                (
                    SELECT
                        COUNT(m.chat_id)
                    FROM
                        chat c
                    LEFT JOIN
                        message m
                    ON
                        c.chat_id = m.chat_id
                        AND m.sender_user_uuid IS NOT NULL
                        AND m.sender_user_domain IS NOT NULL
                        AND (m.sender_user_uuid != ?3 OR m.sender_user_domain != ?4)
                        AND m.timestamp > c.last_read
                        AND m.status != ?1
                    WHERE
                        c.muted_until IS NULL OR c.muted_until <= ?2
                ) + (
                    SELECT
                        COUNT(*)
                    FROM
                        chat c
                    INNER JOIN
                        message m
                    ON
                        c.chat_id = m.chat_id
                        AND m.mentions_me
                        AND m.timestamp > c.last_read
                        AND m.status != ?1
                    WHERE
                        c.muted_until > ?2
                ) AS "count!: i64""#,
            excluded_status,
            now,
            our_user_uuid,
            our_user_domain,
        )
        .fetch_one(connection.as_mut())
        .await?;
        // Count the unread contact requests separately
        let announcements = query_scalar!(
            r#"SELECT
                COUNT(*) AS "count: i64"
            FROM
                chat c
            INNER JOIN
                message m
            ON
                c.chat_id = m.chat_id
                AND m.sender_user_uuid IS NULL
                AND m.timestamp > c.last_read
                AND m.status != ?1
            WHERE
                c.is_incoming
                AND NOT c.is_confirmed_connection
                AND c.status = ?3
                AND (c.muted_until IS NULL OR c.muted_until <= ?2)"#,
            excluded_status,
            now,
            SqlChatStatus::Active,
        )
        .fetch_one(connection.as_mut())
        .await?;
        Ok(usize::try_from(messages + announcements).expect("usize overflow"))
    }

    /// Returns the earliest time after `now` at which a chat mute runs out.
    ///
    /// Chats muted forever never run out and are skipped.
    pub(crate) async fn next_mute_expiry(
        mut connection: impl ReadConnection,
        now: DateTime<Utc>,
    ) -> sqlx::Result<Option<DateTime<Utc>>> {
        let forever = ChatMuted::Forever.into_date_time();
        query_scalar!(
            r#"SELECT
                MIN(muted_until) AS "muted_until?: _"
            FROM
                chat
            WHERE
                muted_until > ?1
                AND muted_until < ?2"#,
            now,
            forever,
        )
        .fetch_one(connection.as_mut())
        .await
    }

    pub(crate) async fn set_muted_until(
        mut connection: impl WriteConnection,
        chat_id: ChatId,
        muted_until: Option<ChatMuted>,
    ) -> sqlx::Result<()> {
        let muted_until = muted_until.map(ChatMuted::into_date_time);
        query!(
            "UPDATE chat SET muted_until = ?1 WHERE chat_id = ?2",
            muted_until,
            chat_id,
        )
        .execute(connection.as_mut())
        .await?;
        connection.notifier().update(chat_id);
        Ok(())
    }

    /// Load the watermark (last read, notified until) for a chat.
    pub(crate) async fn load_watermark(
        mut connection: impl ReadConnection,
        chat_id: ChatId,
    ) -> sqlx::Result<Option<(DateTime<Utc>, Option<DateTime<Utc>>)>> {
        struct Watermark {
            last_read: DateTime<Utc>,
            notified_until: Option<DateTime<Utc>>,
        }
        query_as!(
            Watermark,
            r#"SELECT
                last_read AS "last_read: _",
                notified_until AS "notified_until: _"
            FROM chat
            WHERE chat_id = ?"#,
            chat_id,
        )
        .fetch_optional(connection.as_mut())
        .await
        .map(|watermark| {
            let Watermark {
                last_read,
                notified_until,
            } = watermark?;
            Some((last_read, notified_until))
        })
    }

    /// Advances the `notified_until` watermark; never moves it backwards.
    pub(crate) async fn set_notified_until(
        mut connection: impl WriteConnection,
        chat_id: ChatId,
        notified_until: DateTime<Utc>,
    ) -> sqlx::Result<()> {
        let result = query!(
            "UPDATE chat SET notified_until = ?1
            WHERE chat_id = ?2 AND (notified_until IS NULL OR notified_until < ?1)",
            notified_until,
            chat_id,
        )
        .execute(connection.as_mut())
        .await?;
        if result.rows_affected() > 0 {
            connection.notifier().update(chat_id);
        }
        Ok(())
    }

    pub(crate) async fn unread_counts(
        connection: impl ReadConnection,
        chat_id: ChatId,
        own_user: &UserId,
    ) -> sqlx::Result<UnreadCounts> {
        Ok(Self::unread_counts_many(connection, &[chat_id], own_user)
            .await?
            .remove(&chat_id)
            .unwrap_or_default())
    }

    pub(super) async fn set_chat_type(
        &self,
        mut connection: impl WriteConnection,
        chat_type: &ChatType,
    ) -> sqlx::Result<()> {
        match chat_type {
            ChatType::HandleConnection(username) => {
                query!(
                    "UPDATE chat SET
                        connection_user_uuid = NULL,
                        connection_user_domain = NULL,
                        connection_user_handle = ?,
                        is_confirmed_connection = false,
                        is_incoming = false
                    WHERE chat_id = ?",
                    username,
                    self.id,
                )
                .execute(connection.as_mut())
                .await?;
            }
            ChatType::Connection(user_id) => {
                let uuid = user_id.uuid();
                let domain = user_id.domain();
                query!(
                    "UPDATE chat SET
                        connection_user_uuid = ?,
                        connection_user_domain = ?,
                        is_confirmed_connection = true
                    WHERE chat_id = ?",
                    uuid,
                    domain,
                    self.id,
                )
                .execute(connection.as_mut())
                .await?;
            }
            ChatType::Group(_) => {
                query!(
                    "UPDATE chat SET
                        connection_user_uuid = NULL,
                        connection_user_domain = NULL
                    WHERE chat_id = ?",
                    self.id,
                )
                .execute(connection.as_mut())
                .await?;
            }
            ChatType::TargetedMessageConnection(user_id) => {
                let uuid = user_id.uuid();
                let domain = user_id.domain();
                query!(
                    "UPDATE chat SET
                        connection_user_uuid = ?,
                        connection_user_domain = ?,
                        is_confirmed_connection = false,
                        is_incoming = false
                    WHERE chat_id = ?",
                    uuid,
                    domain,
                    self.id,
                )
                .execute(connection.as_mut())
                .await?;
            }
            ChatType::PendingConnection(user_id) => {
                let uuid = user_id.uuid();
                let domain = user_id.domain();
                query!(
                    "UPDATE chat SET
                        connection_user_uuid = ?,
                        connection_user_domain = ?,
                        is_confirmed_connection = false,
                        is_incoming = true
                    WHERE chat_id = ?",
                    uuid,
                    domain,
                    self.id,
                )
                .execute(connection.as_mut())
                .await?;
            }
        }
        connection.notifier().update(self.id);

        Ok(())
    }

    async fn load_past_members(
        mut connection: impl ReadConnection,
        chat_id: ChatId,
    ) -> sqlx::Result<Vec<SqlPastMember>> {
        let mut members = query_as!(
            SqlPastMember,
            r#"SELECT
                member_user_uuid AS "member_user_uuid: _",
                member_user_domain AS "member_user_domain: _"
            FROM chat_past_member
            WHERE chat_id = ?"#,
            chat_id
        )
        .fetch_all(connection.as_mut())
        .await?;
        // make the order deterministic
        members.sort_unstable_by(|a, b| {
            a.member_user_uuid
                .cmp(&b.member_user_uuid)
                .then(a.member_user_domain.cmp(&b.member_user_domain))
        });
        Ok(members)
    }

    #[cfg(feature = "test_utils")]
    pub(crate) async fn self_updated_at(
        mut connection: impl ReadConnection,
        chat_id: ChatId,
    ) -> sqlx::Result<Option<DateTime<Utc>>> {
        sqlx::query_scalar(
            r#"SELECT
                g.self_updated_at AS "self_updated_at: _"
            FROM chat c
            INNER JOIN "group" g ON g.group_id = c.group_id
            WHERE c.chat_id = ?"#,
        )
        .bind(chat_id)
        .fetch_optional(connection.as_mut())
        .await
        .map(Option::flatten)
    }

    #[cfg(feature = "test_utils")]
    pub(crate) async fn set_self_updated_at(
        mut connection: impl WriteConnection,
        chat_id: ChatId,
        self_updated_at: DateTime<Utc>,
    ) -> sqlx::Result<()> {
        sqlx::query(
            r#"UPDATE "group"
            SET self_updated_at = ?1
            WHERE group_id = (
                SELECT group_id FROM chat WHERE chat_id = ?2
            )
            "#,
        )
        .bind(self_updated_at)
        .bind(chat_id)
        .execute(connection.as_mut())
        .await?;
        Ok(())
    }

    #[cfg(feature = "test_utils")]
    pub(crate) async fn pq_self_updated_at(
        mut connection: impl ReadConnection,
        chat_id: ChatId,
    ) -> sqlx::Result<Option<DateTime<Utc>>> {
        sqlx::query_scalar(
            r#"SELECT
                pq.self_updated_at AS "self_updated_at: _"
            FROM chat c
            INNER JOIN pq_group pq ON pq.t_group_id = c.group_id
            WHERE c.chat_id = ?"#,
        )
        .bind(chat_id)
        .fetch_optional(connection.as_mut())
        .await
        .map(Option::flatten)
    }

    #[cfg(feature = "test_utils")]
    pub(crate) async fn set_pq_self_updated_at(
        mut connection: impl WriteConnection,
        chat_id: ChatId,
        self_updated_at: DateTime<Utc>,
    ) -> sqlx::Result<()> {
        sqlx::query(
            r#"UPDATE pq_group
            SET self_updated_at = ?1
            WHERE t_group_id = (
                SELECT group_id FROM chat WHERE chat_id = ?2
            )
            "#,
        )
        .bind(self_updated_at)
        .bind(chat_id)
        .execute(connection.as_mut())
        .await?;
        Ok(())
    }

    /// Return `true` if the given chat is a 1:1 chat with a blocked contact.
    ///
    /// If the chat does not exist, returns `false`.
    pub(crate) async fn is_blocked(
        mut connection: impl ReadConnection,
        chat_id: ChatId,
    ) -> sqlx::Result<bool> {
        let is_blocked = query_scalar!(
            r#"SELECT
                c.user_uuid IS NOT NULL AS "is_blocked!: bool"
            FROM chat
            LEFT JOIN blocked_contact c
                ON c.user_uuid = chat.connection_user_uuid
                AND c.user_domain = chat.connection_user_domain
            WHERE chat_id = ?
            "#,
            chat_id,
        )
        .fetch_optional(connection.as_mut())
        .await?;
        Ok(is_blocked.unwrap_or(false))
    }

    /// Loads the group id of the chat and whether its contact is blocked.
    pub(crate) async fn load_group_id_and_is_blocked(
        mut connection: impl ReadConnection,
        chat_id: ChatId,
    ) -> sqlx::Result<Option<(GroupId, bool)>> {
        struct Row {
            group_id: GroupIdWrapper,
            is_blocked: bool,
        }
        let row = query_as!(
            Row,
            r#"SELECT
                chat.group_id AS "group_id: _",
                c.user_uuid IS NOT NULL AS "is_blocked!: bool"
            FROM chat
            LEFT JOIN blocked_contact c
                ON c.user_uuid = chat.connection_user_uuid
                AND c.user_domain = chat.connection_user_domain
            WHERE chat_id = ?
            "#,
            chat_id,
        )
        .fetch_optional(connection.as_mut())
        .await?;
        Ok(row.map(|row| (GroupId::from(row.group_id), row.is_blocked)))
    }

    pub(crate) async fn load_is_apq(
        mut connection: impl ReadConnection,
        chat_id: ChatId,
    ) -> sqlx::Result<bool> {
        query_scalar!(
            r#"SELECT EXISTS(
                SELECT 1 FROM chat c
                INNER JOIN "group" t ON c.group_id = t.group_id
                INNER JOIN pq_group pq ON pq.t_group_id = t.group_id
                WHERE chat_id = ?
            ) AS "exists: _""#,
            chat_id,
        )
        .fetch_one(connection.as_mut())
        .await
    }
}

#[cfg(test)]
pub mod tests {
    use std::mem;

    use aircommon::time::TimeStamp;
    use chrono::{Days, Duration};
    use sqlx::SqlitePool;
    use uuid::Uuid;

    use crate::{
        InactiveChat, MessageDraft,
        chats::messages::persistence::tests::{
            test_chat_message, test_chat_message_at, test_chat_message_from,
            test_chat_message_with_salt,
        },
        clients::block_contact::BlockedContact,
        db::access::{DbAccess, WriteDbConnection},
    };

    use super::*;

    pub(crate) fn test_chat() -> Chat {
        let id = ChatId {
            uuid: Uuid::new_v4(),
        };
        Chat {
            id,
            group_id: GroupId::from_slice(&[0; 32]),
            last_read: Utc::now(),
            last_message_at: None,
            status: ChatStatus::Active,
            chat_type: ChatType::Group(ChatAttributes {
                title: "Test chat".to_string(),
                picture: None,
            }),
            muted_until: None,
            notified_until: None,
        }
    }

    /// The PQ group is keyed by its own group id and points at the T group
    /// through `t_group_id`, so the two ids must not be conflated.
    #[sqlx::test]
    async fn load_is_apq(pool: SqlitePool) -> anyhow::Result<()> {
        let pool = DbAccess::for_tests(pool);
        let mut connection = pool.write().await?;
        let mut txn = connection.begin().await?;

        let chat = test_chat();
        chat.store(&mut txn).await?;
        sqlx::query(
            r#"INSERT INTO "group" (
                group_id,
                identity_link_wrapper_key,
                group_state_ear_key,
                room_state
            ) VALUES (?, ?, ?, ?)"#,
        )
        .bind(chat.group_id.as_slice())
        .bind([0u8; 32].as_slice())
        .bind([0u8; 32].as_slice())
        .bind([0u8; 32].as_slice())
        .execute(txn.as_mut())
        .await?;

        assert!(!Chat::load_is_apq(&mut txn, chat.id).await?);

        sqlx::query(
            "INSERT INTO pq_group (group_id, t_group_id, self_updated_at)
            VALUES (?, ?, ?)",
        )
        .bind([1u8; 32].as_slice())
        .bind(chat.group_id.as_slice())
        .bind(0)
        .execute(txn.as_mut())
        .await?;

        assert!(Chat::load_is_apq(&mut txn, chat.id).await?);

        Ok(())
    }

    #[sqlx::test]
    async fn store_load(pool: SqlitePool) -> anyhow::Result<()> {
        let pool = DbAccess::for_tests(pool);
        let mut connection = pool.write().await?;
        let mut txn = connection.begin().await?;

        let chat = test_chat();
        chat.store(&mut txn).await?;
        let loaded = Chat::load(txn, &chat.id).await?.expect("missing chat");
        assert_eq!(loaded, chat);

        Ok(())
    }

    #[sqlx::test]
    async fn store_load_by_group_id(pool: SqlitePool) -> anyhow::Result<()> {
        let pool = DbAccess::for_tests(pool);
        let mut connection = pool.write().await?;
        let mut txn = connection.begin().await?;

        let chat = test_chat();
        chat.store(&mut txn).await?;
        let loaded = Chat::load_by_group_id(txn, &chat.group_id)
            .await?
            .expect("missing chat");
        assert_eq!(loaded, chat);

        Ok(())
    }

    #[sqlx::test]
    async fn store_load_all(pool: SqlitePool) -> anyhow::Result<()> {
        let pool = DbAccess::for_tests(pool);
        let mut connection = pool.write().await?;
        let mut txn = connection.begin().await?;

        let mut chat_a = test_chat();
        chat_a.store(&mut txn).await?;

        let mut chat_b = test_chat();
        chat_b.store(&mut txn).await?;

        let chat_ids = Chat::load_ordered_ids(&mut txn).await?;
        let mut loaded = Vec::with_capacity(chat_ids.len());
        for chat_id in chat_ids {
            loaded.push(Chat::load(&mut txn, &chat_id).await?.unwrap());
        }

        // Both chats don't have a message, so the order is by chat_id as tie breaker.
        if chat_a.id() > chat_b.id() {
            mem::swap(&mut chat_a, &mut chat_b);
        }

        assert_eq!(loaded, [chat_a, chat_b]);

        Ok(())
    }

    #[sqlx::test]
    async fn load_ordered_ids(pool: SqlitePool) -> anyhow::Result<()> {
        let pool = DbAccess::for_tests(pool);
        let mut connection = pool.write().await?;

        // Chat without a message
        let chat_1 = test_chat();
        chat_1.store(&mut connection).await?;

        // Chat with a message
        let chat_2 = test_chat();
        chat_2.store(&mut connection).await?;
        let message = test_chat_message(chat_2.id());
        message.store(&mut connection).await?;

        // Chat with another more recent message
        let chat_3 = test_chat();
        chat_3.store(&mut connection).await?;
        let mut message = test_chat_message(chat_3.id());
        message.set_timestamp(Utc::now().checked_add_days(Days::new(1)).unwrap().into());
        message.store(&mut connection).await?;

        // Chat with an empty draft message
        let chat_4 = test_chat();
        chat_4.store(&mut connection).await?;
        let mut message = test_chat_message(chat_4.id());
        message.set_timestamp(Utc::now().checked_add_days(Days::new(2)).unwrap().into());
        message.store(&mut connection).await?;
        MessageDraft {
            message: "    ".into(), // Whitespace only
            editing_id: None,
            updated_at: Utc::now(),
            in_reply_to: None,
            is_committed: false,
        }
        .store(&mut connection, chat_4.id())
        .await?;

        // Chat with a draft message
        let chat_5 = test_chat();
        chat_5.store(&mut connection).await?;
        let message = test_chat_message(chat_5.id());
        message.store(&mut connection).await?;
        MessageDraft {
            message: "Hello, world!".to_string(),
            editing_id: Some(message.id()),
            in_reply_to: None,
            updated_at: Utc::now(),
            is_committed: true,
        }
        .store(&mut connection, chat_5.id())
        .await?;

        // Chat with a more recent draft message
        let chat_6 = test_chat();
        chat_6.store(&mut connection).await?;
        let message = test_chat_message(chat_6.id());
        message.store(&mut connection).await?;
        MessageDraft {
            message: "Hello, world!".to_string(),
            editing_id: Some(message.id()),
            in_reply_to: None,
            updated_at: Utc::now().checked_add_days(Days::new(1)).unwrap(),
            is_committed: true,
        }
        .store(&mut connection, chat_6.id())
        .await?;

        let loaded = Chat::load_ordered_ids(&mut connection).await?;
        assert_eq!(
            loaded,
            [
                chat_6.id(), // Has the most recent draft message
                chat_5.id(), // Has a draft message
                chat_4.id(), // Empty draft message, but most recent message
                chat_3.id(), // Second most recent message
                chat_2.id(), // Has a message
                chat_1.id()  // No message
            ]
        );

        Ok(())
    }

    #[sqlx::test]
    async fn drafts_of_unwritable_chats_are_ignored(pool: SqlitePool) -> anyhow::Result<()> {
        let pool = DbAccess::for_tests(pool);
        let mut connection = pool.write().await?;

        let now = Utc::now();
        let draft = MessageDraft {
            message: "Hello, world!".to_string(),
            editing_id: None,
            in_reply_to: None,
            updated_at: now,
            is_committed: true,
        };

        let active = test_chat();
        active.store(&mut connection).await?;
        test_chat_message_at(active.id(), [0; 16], (now + Duration::days(1)).into())
            .store(&mut connection)
            .await?;

        let inactive = test_chat();
        inactive.store(&mut connection).await?;
        test_chat_message_at(inactive.id(), [0; 16], now.into())
            .store(&mut connection)
            .await?;
        draft.store(&mut connection, inactive.id()).await?;
        let mut txn = connection.begin().await?;
        Chat::update_status(&mut txn, inactive.id(), &ChatStatus::inactive(Vec::new())).await?;
        txn.commit().await?;

        let blocked_user = UserId::random("localhost".parse().unwrap());
        let mut blocked = test_chat();
        blocked.chat_type = ChatType::Connection(blocked_user.clone());
        blocked.store(&mut connection).await?;
        test_chat_message_at(blocked.id(), [0; 16], (now - Duration::days(1)).into())
            .store(&mut connection)
            .await?;
        draft.store(&mut connection, blocked.id()).await?;
        BlockedContact::new(blocked_user)
            .store(&mut connection)
            .await?;

        let loaded = Chat::load_ordered_ids(&mut connection).await?;
        assert_eq!(loaded, [active.id(), inactive.id(), blocked.id()]);
        let loaded = MessageDraft::load(&mut connection, inactive.id()).await?;
        assert_eq!(loaded, None);
        let loaded = MessageDraft::load(&mut connection, blocked.id()).await?;
        assert_eq!(loaded, None);

        // The draft is kept for when the user is added back.
        let mut txn = connection.begin().await?;
        Chat::update_status(&mut txn, inactive.id(), &ChatStatus::Active).await?;
        txn.commit().await?;

        let loaded = Chat::load_ordered_ids(&mut connection).await?;
        assert_eq!(loaded, [inactive.id(), active.id(), blocked.id()]);
        let loaded = MessageDraft::load(&mut connection, inactive.id()).await?;
        assert_eq!(loaded.map(|draft| draft.message), Some(draft.message));

        Ok(())
    }

    #[sqlx::test]
    async fn update_chat_picture(pool: SqlitePool) -> anyhow::Result<()> {
        let pool = DbAccess::for_tests(pool);
        let mut connection = pool.write().await?;
        let mut txn = connection.begin().await?;

        let mut chat = test_chat();
        chat.store(&mut txn).await?;

        let new_picture = [1, 2, 3];
        Chat::update_picture(&mut txn, chat.id, Some(&new_picture)).await?;

        let ChatType::Group(attributes) = &mut chat.chat_type else {
            panic!("expected group chat");
        };
        attributes.picture = Some(new_picture.to_vec());

        let loaded = Chat::load(txn, &chat.id).await?.unwrap();
        assert_eq!(loaded, chat);

        Ok(())
    }

    #[sqlx::test]
    async fn set_notified_until_roundtrip(pool: SqlitePool) -> anyhow::Result<()> {
        let pool = DbAccess::for_tests(pool);
        let mut connection = pool.write().await?;
        let mut txn = connection.begin().await?;

        let mut chat = test_chat();
        chat.store(&mut txn).await?;

        let loaded = Chat::load(&mut txn, &chat.id).await?.unwrap();
        assert_eq!(loaded.notified_until, None);

        let notified_until = Utc::now();
        Chat::set_notified_until(&mut txn, chat.id, notified_until).await?;
        chat.notified_until = Some(notified_until);

        let loaded = Chat::load(&mut txn, &chat.id).await?.unwrap();
        assert_eq!(loaded, chat);

        // The watermark never moves backwards.
        let earlier = notified_until - chrono::Duration::seconds(10);
        Chat::set_notified_until(&mut txn, chat.id, earlier).await?;

        let loaded = Chat::load(&mut txn, &chat.id).await?.unwrap();
        assert_eq!(loaded, chat);

        Ok(())
    }

    #[sqlx::test]
    async fn store_load_pending(pool: SqlitePool) -> anyhow::Result<()> {
        let pool = DbAccess::for_tests(pool);
        let mut connection = pool.write().await?;
        let mut txn = connection.begin().await?;

        let mut chat = test_chat();
        chat.status = ChatStatus::Pending;
        chat.store(&mut txn).await?;

        let loaded = Chat::load(&mut txn, &chat.id).await?.unwrap();
        assert_eq!(loaded, chat);

        // Joining the group activates the chat.
        Chat::update_status(&mut txn, chat.id, &ChatStatus::Active).await?;
        chat.status = ChatStatus::Active;

        let loaded = Chat::load(txn, &chat.id).await?.unwrap();
        assert_eq!(loaded, chat);

        Ok(())
    }

    #[sqlx::test]
    async fn update_chat_status(pool: SqlitePool) -> anyhow::Result<()> {
        let pool = DbAccess::for_tests(pool);
        let mut connection = pool.write().await?;
        let mut txn = connection.begin().await?;

        let mut chat = test_chat();
        chat.store(&mut txn).await?;

        let mut past_members = vec![
            UserId::random("localhost".parse().unwrap()),
            UserId::random("localhost".parse().unwrap()),
        ];
        // implicit assumption: past members are sorted
        past_members.sort_unstable();

        let status = ChatStatus::Inactive(InactiveChat::new(past_members));
        Chat::update_status(&mut txn, chat.id, &status).await?;

        chat.status = status;
        let loaded = Chat::load(txn, &chat.id).await?.unwrap();
        assert_eq!(loaded, chat);

        Ok(())
    }

    #[sqlx::test]
    async fn delete(pool: SqlitePool) -> anyhow::Result<()> {
        let pool = DbAccess::for_tests(pool);
        let mut connection = pool.write().await?;
        let mut txn = connection.begin().await?;

        let chat = test_chat();
        chat.store(&mut txn).await?;
        let loaded = Chat::load(&mut txn, &chat.id).await?.unwrap();
        assert_eq!(loaded, chat);

        Chat::delete(&mut txn, chat.id).await?;
        let loaded: Option<Chat> = Chat::load(&mut txn, &chat.id).await?;
        assert!(loaded.is_none());

        Ok(())
    }

    #[sqlx::test]
    async fn is_blocked_nonexistent_chat(pool: SqlitePool) -> anyhow::Result<()> {
        let pool = DbAccess::for_tests(pool);
        let mut connection = pool.write().await?;

        let nonexistent_id = ChatId {
            uuid: Uuid::new_v4(),
        };
        let result = Chat::is_blocked(&mut connection, nonexistent_id).await?;
        assert!(!result);
        Ok(())
    }

    #[sqlx::test]
    async fn is_blocked_group_chat(pool: SqlitePool) -> anyhow::Result<()> {
        let pool = DbAccess::for_tests(pool);
        let mut connection = pool.write().await?;

        let chat = test_chat(); // ChatType::Group, no connection_user
        chat.store(&mut connection).await?;
        let result = Chat::is_blocked(&mut connection, chat.id).await?;
        assert!(!result);
        Ok(())
    }

    #[sqlx::test]
    async fn is_blocked_unblocked_connection(pool: SqlitePool) -> anyhow::Result<()> {
        let pool = DbAccess::for_tests(pool);
        let mut connection = pool.write().await?;

        let user_id = UserId::random("localhost".parse().unwrap());
        let mut chat = test_chat();
        chat.chat_type = ChatType::Connection(user_id.clone());
        chat.store(&mut connection).await?;
        let result = Chat::is_blocked(&mut connection, chat.id).await?;
        assert!(!result);
        Ok(())
    }

    #[sqlx::test]
    async fn is_blocked_blocked_connection(pool: SqlitePool) -> anyhow::Result<()> {
        let pool = DbAccess::for_tests(pool);
        let mut connection = pool.write().await?;

        let user_id = UserId::random("localhost".parse().unwrap());
        let mut chat = test_chat();
        chat.chat_type = ChatType::Connection(user_id.clone());
        chat.store(&mut connection).await?;

        BlockedContact::new(user_id.clone())
            .store(&mut connection)
            .await?;

        let result = Chat::is_blocked(&mut connection, chat.id).await?;
        assert!(result);
        Ok(())
    }

    #[sqlx::test]
    async fn counters(pool: SqlitePool) -> anyhow::Result<()> {
        let pool = DbAccess::for_tests(pool);
        let mut connection = pool.write().await?;

        let own_user = UserId::random("localhost".parse().unwrap());

        let chat_a = test_chat();
        chat_a.store(&mut connection).await?;

        let chat_b = test_chat();
        chat_b.store(&mut connection).await?;

        let message_a = test_chat_message(chat_a.id());
        let message_b = test_chat_message(chat_b.id());

        message_a.store(&mut connection).await?;
        message_b.store(&mut connection).await?;

        let n = Chat::global_unread_message_count(&mut connection, &own_user).await?;
        assert_eq!(n, 2);

        let mut txn = connection.begin().await?;
        Chat::mark_as_read(
            &mut txn,
            [(chat_a.id(), message_a.timestamp() - Duration::seconds(1))],
        )
        .await?;
        txn.commit().await?;
        let n = Chat::unread_counts(&mut connection, chat_a.id(), &own_user)
            .await?
            .messages;
        assert_eq!(n, 1);

        let mut txn = connection.begin().await?;
        Chat::mark_as_read(&mut txn, [(chat_a.id(), Utc::now())]).await?;
        txn.commit().await?;
        let n = Chat::unread_counts(&mut connection, chat_a.id(), &own_user)
            .await?
            .messages;
        assert_eq!(n, 0);

        let mut txn = connection.begin().await?;
        Chat::mark_as_read_until_message_id(&mut txn, chat_b.id(), MessageId::random(), &own_user)
            .await?;
        txn.commit().await?;
        let n = Chat::unread_counts(&mut connection, chat_b.id(), &own_user)
            .await?
            .messages;
        assert_eq!(n, 1);

        let mut txn = connection.begin().await?;
        Chat::mark_as_read_until_message_id(&mut txn, chat_b.id(), message_b.id(), &own_user)
            .await?;
        txn.commit().await?;
        let n = Chat::unread_counts(&mut connection, chat_b.id(), &own_user)
            .await?
            .messages;
        assert_eq!(n, 0);

        let n = Chat::global_unread_message_count(&mut connection, &own_user).await?;
        assert_eq!(n, 0);

        Ok(())
    }

    #[sqlx::test]
    async fn own_messages_are_not_unread(pool: SqlitePool) -> anyhow::Result<()> {
        let pool = DbAccess::for_tests(pool);
        let mut connection = pool.write().await?;

        let own_user = UserId::random("localhost".parse().unwrap());

        let chat = test_chat();
        chat.store(&mut connection).await?;

        // Echo of a message sent by another device of ours.
        let own_message =
            test_chat_message_from(chat.id(), [0; 16], Utc::now().into(), own_user.clone());
        own_message.store(&mut connection).await?;

        let n = Chat::unread_counts(&mut connection, chat.id(), &own_user)
            .await?
            .messages;
        assert_eq!(n, 0);
        let n = Chat::global_unread_message_count(&mut connection, &own_user).await?;
        assert_eq!(n, 0);

        let other_message = test_chat_message_with_salt(chat.id(), [1; 16]);
        other_message.store(&mut connection).await?;

        let n = Chat::unread_counts(&mut connection, chat.id(), &own_user)
            .await?
            .messages;
        assert_eq!(n, 1);
        let n = Chat::global_unread_message_count(&mut connection, &own_user).await?;
        assert_eq!(n, 1);

        Ok(())
    }

    #[sqlx::test]
    async fn next_mute_expiry(pool: SqlitePool) -> anyhow::Result<()> {
        let pool = DbAccess::for_tests(pool);
        let mut connection = pool.write().await?;
        let now: DateTime<Utc> = "2026-01-01T00:00:00Z".parse().unwrap();

        let mute = async |connection: &mut WriteDbConnection, muted_until: Option<ChatMuted>| {
            let chat = test_chat();
            chat.store(&mut *connection).await?;
            Chat::set_muted_until(connection, chat.id(), muted_until).await
        };

        let until = |hours| Some(ChatMuted::Until(now + Duration::hours(hours)));

        mute(&mut connection, None).await?;
        mute(&mut connection, Some(ChatMuted::Forever)).await?;
        mute(&mut connection, until(-1)).await?;
        assert_eq!(Chat::next_mute_expiry(&mut connection, now).await?, None);

        mute(&mut connection, until(2)).await?;
        mute(&mut connection, until(1)).await?;
        assert_eq!(
            Chat::next_mute_expiry(&mut connection, now).await?,
            Some(now + Duration::hours(1))
        );

        Ok(())
    }

    #[sqlx::test]
    async fn a_stored_mute_loads_back_unchanged(pool: SqlitePool) -> anyhow::Result<()> {
        let pool = DbAccess::for_tests(pool);
        let until: DateTime<Utc> = "2026-01-01T08:00:00Z".parse().unwrap();

        pool.with_write_transaction(async |txn| -> anyhow::Result<()> {
            for muted_until in [
                Some(ChatMuted::Forever),
                Some(ChatMuted::Until(until)),
                None,
            ] {
                let chat = test_chat();
                chat.store(&mut *txn).await?;
                Chat::set_muted_until(&mut *txn, chat.id(), muted_until).await?;

                let loaded = Chat::load(&mut *txn, &chat.id()).await?.unwrap();
                assert_eq!(loaded.muted_until, muted_until);
            }
            Ok(())
        })
        .await
    }

    #[sqlx::test]
    async fn unread_mentions_counting(pool: SqlitePool) -> anyhow::Result<()> {
        let pool = DbAccess::for_tests(pool);
        let mut connection = pool.write().await?;

        let own_user = UserId::random("localhost".parse().unwrap());

        let mut chat = test_chat();
        chat.last_read = "2026-01-01T00:00:00Z".parse().unwrap();
        chat.store(&mut connection).await?;

        let t = |secs: u32| -> TimeStamp {
            format!("2026-01-01T00:00:0{secs}Z")
                .parse::<DateTime<Utc>>()
                .unwrap()
                .into()
        };

        // Regular unread message
        let message = test_chat_message_at(chat.id(), [0; 16], t(1));
        message.store(&mut connection).await?;

        // Unread message mentioning the local user
        let mut mention = test_chat_message_at(chat.id(), [1; 16], t(2));
        mention.set_mentions_me(true);
        mention.store(&mut connection).await?;

        // Deleted messages are not counted, even if they mention the user
        let mut deleted = test_chat_message_at(chat.id(), [2; 16], t(3));
        deleted.set_mentions_me(true);
        deleted.store(&mut connection).await?;
        deleted.set_status(MessageStatus::Deleted);
        deleted.update(&mut connection).await?;

        let counts = Chat::unread_counts(&mut connection, chat.id(), &own_user).await?;
        assert_eq!(
            counts,
            UnreadCounts {
                messages: 2,
                mentions: 1
            }
        );

        // Reading up to the mention clears the mention count
        let mut txn = connection.begin().await?;
        Chat::mark_as_read(&mut txn, [(chat.id(), *t(2))]).await?;
        txn.commit().await?;
        let n = Chat::unread_counts(&mut connection, chat.id(), &own_user)
            .await?
            .mentions;
        assert_eq!(n, 0);

        Ok(())
    }

    #[sqlx::test]
    async fn global_unread_count_includes_mentions_in_muted_chats(
        pool: SqlitePool,
    ) -> anyhow::Result<()> {
        let pool = DbAccess::for_tests(pool);
        let mut connection = pool.write().await?;

        let own_user = UserId::random("localhost".parse().unwrap());

        let last_read = "2026-01-01T00:00:00Z".parse().unwrap();
        let t1: TimeStamp = "2026-01-01T00:00:01Z"
            .parse::<DateTime<Utc>>()
            .unwrap()
            .into();

        // Muted chat with a regular message and a mention
        let mut muted_chat = test_chat();
        muted_chat.last_read = last_read;
        muted_chat.store(&mut connection).await?;
        Chat::set_muted_until(&mut connection, muted_chat.id(), Some(ChatMuted::Forever)).await?;

        test_chat_message_at(muted_chat.id(), [0; 16], t1)
            .store(&mut connection)
            .await?;
        let mut mention = test_chat_message_at(muted_chat.id(), [1; 16], t1);
        mention.set_mentions_me(true);
        mention.store(&mut connection).await?;

        // Unmuted chat with a regular message
        let mut chat = test_chat();
        chat.last_read = last_read;
        chat.store(&mut connection).await?;
        test_chat_message_at(chat.id(), [2; 16], t1)
            .store(&mut connection)
            .await?;

        // The muted chat contributes only its mention
        let n = Chat::global_unread_message_count(&mut connection, &own_user).await?;
        assert_eq!(n, 2);

        Ok(())
    }

    /// Regression test: `mark_as_read_until_message_id` must never move
    /// `last_read` backwards.
    #[sqlx::test]
    async fn last_read_never_goes_backwards(pool: SqlitePool) -> anyhow::Result<()> {
        let pool = DbAccess::for_tests(pool);
        let mut connection = pool.write().await?;

        let own_user = UserId::random("localhost".parse().unwrap());

        let mut chat = test_chat();
        let t0: DateTime<Utc> = "2026-01-01T00:00:00Z".parse().unwrap();
        let t1: TimeStamp = "2026-01-01T00:00:01Z"
            .parse::<DateTime<Utc>>()
            .unwrap()
            .into();
        let t2: TimeStamp = "2026-01-01T00:00:02Z"
            .parse::<DateTime<Utc>>()
            .unwrap()
            .into();
        chat.last_read = t0;
        chat.store(&mut connection).await?;

        let older_message = test_chat_message_at(chat.id(), [0; 16], t1);
        older_message.store(&mut connection).await?;

        let newer_message = test_chat_message_at(chat.id(), [1; 16], t2);
        newer_message.store(&mut connection).await?;

        // Advance last_read to the newer message (simulating the send
        // transaction calling mark_as_read_until_message_id).
        let mut txn = connection.begin().await?;
        let (marked, _) =
            Chat::mark_as_read_until_message_id(&mut txn, chat.id(), newer_message.id(), &own_user)
                .await?;
        txn.commit().await?;
        assert!(marked);

        let n = Chat::unread_counts(&mut connection, chat.id(), &own_user)
            .await?
            .messages;
        assert_eq!(n, 0, "both messages should be read");

        // Now attempt to mark as read with the older message (simulating a
        // stale debounced mark-as-read arriving late). This must NOT move
        // last_read backwards.
        let mut txn = connection.begin().await?;
        let (marked, _) =
            Chat::mark_as_read_until_message_id(&mut txn, chat.id(), older_message.id(), &own_user)
                .await?;
        txn.commit().await?;
        assert!(!marked, "last_read must not go backwards");

        let n = Chat::unread_counts(&mut connection, chat.id(), &own_user)
            .await?
            .messages;
        assert_eq!(n, 0, "messages must still be read after stale mark-as-read");

        Ok(())
    }
}
