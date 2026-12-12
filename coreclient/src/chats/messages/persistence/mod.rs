// SPDX-FileCopyrightText: 2023 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

mod delete;
mod mention_backfill;

use std::{collections::HashMap, fmt};

use aircommon::{
    codec::{BlobDecoded, BlobEncoded, PersistenceCodec},
    identifiers::{EventId, Fqdn, MimiId, UserId},
    time::TimeStamp,
};
use anyhow::{Context, bail};
use chrono::{DateTime, Utc};
use indexmap::IndexMap;
use mimi_content::{MessageStatus, MimiContent};
use openmls::group::GroupId;
use serde::{Deserialize, Serialize};
use sqlx::{query, query_as, query_scalar};
use tokio_stream::StreamExt;
use tracing::{error, warn};
use uuid::Uuid;

use crate::{
    Chat, ChatId, ChatMessage, ContentMessage, Message, SystemMessage,
    chats::{
        messages::{InReplyToMessage, edit::MessageEdit},
        reactions::Reaction,
    },
    clients::attachment::{MessageAttachmentRecord, MessageAttachments},
    db::{
        access::{ReadConnection, WriteConnection},
        id_set::json_id_set,
    },
};

use super::{ErrorMessage, EventMessage};

pub(crate) use delete::*;
pub(crate) use mention_backfill::backfill_mentions;

const UNKNOWN_MESSAGE_VERSION: u16 = 0;
const CURRENT_MESSAGE_VERSION: u16 = 1;

#[derive(Serialize, Deserialize)]
pub struct VersionedMessage {
    #[serde(default = "VersionedMessage::unknown_message_version")]
    pub(crate) version: u16,
    // TODO: avoid double serde
    #[serde(default, with = "aircommon::codec::bytes_compat")]
    pub(crate) content: Vec<u8>,
}

impl fmt::Debug for VersionedMessage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VersionedMessage")
            .field("version", &self.version)
            .field("content_len", &self.content.len())
            .finish_non_exhaustive()
    }
}

impl VersionedMessage {
    const fn unknown_message_version() -> u16 {
        UNKNOWN_MESSAGE_VERSION
    }
}

impl VersionedMessage {
    fn to_event_message(&self) -> anyhow::Result<EventMessage> {
        match self.version {
            CURRENT_MESSAGE_VERSION => {
                Ok(PersistenceCodec::from_slice::<EventMessage>(&self.content)?)
            }
            other => bail!("unknown event message version: {other}"),
        }
    }

    pub(crate) fn to_mimi_content(&self) -> anyhow::Result<MimiContent> {
        match self.version {
            CURRENT_MESSAGE_VERSION => {
                Ok(PersistenceCodec::from_slice::<MimiContent>(&self.content)?)
            }
            other => bail!("unknown mimi content message version: {other}"),
        }
    }

    fn from_event_message(
        event: &EventMessage,
    ) -> Result<VersionedMessage, aircommon::codec::Error> {
        Ok(VersionedMessage {
            version: CURRENT_MESSAGE_VERSION,
            content: PersistenceCodec::to_vec(&event)?,
        })
    }

    pub(crate) fn from_mimi_content(
        content: &MimiContent,
    ) -> Result<VersionedMessage, aircommon::codec::Error> {
        Ok(VersionedMessage {
            version: CURRENT_MESSAGE_VERSION,
            content: PersistenceCodec::to_vec(&content)?,
        })
    }
}

use super::{MessageId, TimestampedMessage};

struct SqlMention {
    user_uuid: Uuid,
    user_domain: Fqdn,
}

impl From<SqlMention> for UserId {
    fn from(
        SqlMention {
            user_uuid,
            user_domain,
        }: SqlMention,
    ) -> Self {
        UserId::new(user_uuid, user_domain)
    }
}

pub(crate) struct SqlChatMessage {
    pub(crate) message_id: MessageId,
    pub(crate) mimi_id: Option<MimiId>,
    pub(crate) chat_id: ChatId,
    pub(crate) timestamp: TimeStamp,
    pub(crate) sender_user_uuid: Option<Uuid>,
    pub(crate) sender_user_domain: Option<Fqdn>,
    pub(crate) content: BlobDecoded<VersionedMessage>,
    pub(crate) sent: bool,
    pub(crate) status: i64,
    pub(crate) edited_at: Option<TimeStamp>,
    pub(crate) is_blocked: bool,
    pub(crate) in_reply_to_mimi_id: Option<MimiId>,
    pub(crate) mentions_me: bool,
}

impl From<SqlChatMessage> for ChatMessage {
    fn from(
        SqlChatMessage {
            message_id,
            mimi_id,
            chat_id,
            timestamp,
            sender_user_uuid,
            sender_user_domain,
            content,
            sent,
            status,
            edited_at,
            is_blocked,
            in_reply_to_mimi_id,
            mentions_me,
        }: SqlChatMessage,
    ) -> Self {
        let (message, event_mimi_id) = match (sender_user_uuid, sender_user_domain) {
            // user message
            (Some(sender_user_uuid), Some(sender_user_domain)) => {
                let sender = UserId::new(sender_user_uuid, sender_user_domain);
                let message = content
                    .into_inner()
                    .to_mimi_content()
                    .map(|content| {
                        Message::Content(Box::new(ContentMessage {
                            sender,
                            sent,
                            content,
                            mimi_id,
                            edited_at,
                        }))
                    })
                    .unwrap_or_else(|e| {
                        warn!("Message parsing failed: {e}");
                        Message::Event(EventMessage::Error(ErrorMessage::new(
                            "Message parsing failed".to_owned(),
                        )))
                    });
                (message, None)
            }
            // system message
            _ => {
                let event = content.into_inner().to_event_message().unwrap_or_else(|e| {
                    warn!("Event parsing failed: {e}");
                    EventMessage::Error(ErrorMessage::new("Event parsing failed".to_owned()))
                });
                (Message::Event(event), mimi_id)
            }
        };

        let timestamped_message = TimestampedMessage {
            timestamp,
            message,
            mentions_me,
            // Populated by `augment` after the row is decoded.
            mentions: Vec::new(),
        };
        let status = if is_blocked {
            MessageStatus::Hidden
        } else {
            u8::try_from(status)
                .map(MessageStatus::from)
                .unwrap_or(MessageStatus::Unread)
        };

        ChatMessage {
            message_id,
            chat_id,
            in_reply_to: in_reply_to_mimi_id.map(|id| (id, None)),
            timestamped_message,
            status,
            event_mimi_id,
            // Populated by `augment` after the row is decoded.
            reactions: IndexMap::new(),
            edit_count: 0,
        }
    }
}

impl ChatMessage {
    pub(crate) async fn load(
        mut connection: impl ReadConnection,
        message_id: MessageId,
    ) -> sqlx::Result<Option<Self>> {
        query_as!(
            SqlChatMessage,
            r#"SELECT
                message_id AS "message_id: _",
                mimi_id AS "mimi_id: _",
                chat_id AS "chat_id: _",
                timestamp AS "timestamp: _",
                sender_user_uuid AS "sender_user_uuid: _",
                sender_user_domain AS "sender_user_domain: _",
                content AS "content: _",
                sent,
                status,
                edited_at AS "edited_at: _",
                b.user_uuid IS NOT NULL AS "is_blocked!: _",
                in_reply_to_mimi_id AS "in_reply_to_mimi_id: _",
                mentions_me
            FROM message
            LEFT JOIN blocked_contact b ON b.user_uuid = sender_user_uuid
                AND b.user_domain = sender_user_domain
            WHERE message_id = ?
            "#,
            message_id,
        )
        .fetch_optional(connection.as_mut())
        .await?
        .map(ChatMessage::from)
        .with_loaded_in_reply_to(&mut connection)
        .await
    }

    pub(crate) async fn load_by_mimi_id(
        mut connection: impl ReadConnection,
        mimi_id: &MimiId,
    ) -> sqlx::Result<Option<Self>> {
        query_as!(
            SqlChatMessage,
            r#"SELECT
                message_id AS "message_id: _",
                mimi_id AS "mimi_id: _",
                chat_id AS "chat_id: _",
                timestamp AS "timestamp: _",
                sender_user_uuid AS "sender_user_uuid: _",
                sender_user_domain AS "sender_user_domain: _",
                content AS "content: _",
                sent,
                status,
                edited_at AS "edited_at: _",
                b.user_uuid IS NOT NULL AS "is_blocked!: _",
                in_reply_to_mimi_id AS "in_reply_to_mimi_id: _",
                mentions_me
            FROM message
            LEFT JOIN blocked_contact b ON b.user_uuid = sender_user_uuid
                AND b.user_domain = sender_user_domain
            WHERE mimi_id = ?
            "#,
            mimi_id,
        )
        .fetch_optional(connection.as_mut())
        .await?
        .map(ChatMessage::from)
        .with_loaded_in_reply_to(&mut connection)
        .await
    }

    pub(crate) async fn load_event_id(
        mut connection: impl ReadConnection,
        message_id: MessageId,
    ) -> sqlx::Result<Option<EventId>> {
        query_scalar!(
            r#"SELECT event_id AS "event_id: EventId" FROM message WHERE message_id = ?"#,
            message_id,
        )
        .fetch_optional(connection.as_mut())
        .await
        .map(Option::flatten)
    }

    pub(crate) async fn load_ids_by_event_id(
        mut connection: impl ReadConnection,
        event_id: &EventId,
    ) -> sqlx::Result<Vec<MessageId>> {
        query_scalar!(
            r#"SELECT message_id AS "message_id: MessageId" FROM message WHERE event_id = ?"#,
            event_id,
        )
        .fetch_all(connection.as_mut())
        .await
    }

    /// Decode a single row from the query stream, skipping rows that fail.
    fn decode_row(res: sqlx::Result<SqlChatMessage>) -> Option<sqlx::Result<ChatMessage>> {
        let message = res
            .inspect_err(|e| warn!("Error loading message: {e}"))
            .ok()?;
        Some(Ok(message.into()))
    }

    /// Trim the extra sentinel row used to detect more messages,
    /// optionally reverse, and return whether more messages exist.
    fn trim_sentinel(messages: &mut Vec<ChatMessage>, limit: u32, reverse: bool) -> bool {
        let has_more = messages.len() > limit as usize;
        messages.truncate(limit as usize);
        if reverse {
            messages.reverse();
        }
        has_more
    }

    /// Moves every message of one chat to another.
    pub(crate) async fn move_to_chat(
        mut connection: impl WriteConnection,
        from: ChatId,
        to: ChatId,
    ) -> sqlx::Result<()> {
        query!(
            "UPDATE message SET chat_id = ?1 WHERE chat_id = ?2",
            to,
            from
        )
        .execute(connection.as_mut())
        .await?;
        connection.notifier().update(to);
        Ok(())
    }

    pub(crate) async fn load_multiple(
        mut connection: impl ReadConnection,
        chat_id: ChatId,
        number_of_messages: u32,
    ) -> sqlx::Result<Vec<ChatMessage>> {
        let mut messages: Vec<ChatMessage> = query_as!(
            SqlChatMessage,
            r#"
            SELECT
                message_id AS "message_id: _",
                mimi_id AS "mimi_id: _",
                chat_id AS "chat_id: _",
                timestamp AS "timestamp: _",
                sender_user_uuid AS "sender_user_uuid: _",
                sender_user_domain AS "sender_user_domain: _",
                content AS "content: _",
                sent,
                status,
                edited_at AS "edited_at: _",
                b.user_uuid IS NOT NULL AS "is_blocked!: _",
                in_reply_to_mimi_id AS "in_reply_to_mimi_id: _",
                mentions_me
            FROM message
            LEFT JOIN blocked_contact b ON b.user_uuid = sender_user_uuid
                AND b.user_domain = sender_user_domain
            WHERE chat_id = ?
            ORDER BY timestamp DESC, message_id DESC
            LIMIT ?"#,
            chat_id,
            number_of_messages,
        )
        .fetch(connection.as_mut())
        .filter_map(Self::decode_row)
        .collect::<sqlx::Result<Vec<_>>>()
        .await?;

        messages.reverse();
        let messages = messages.with_loaded_in_reply_to(&mut connection).await?;
        Ok(messages)
    }

    /// Load messages before (older than) the given cursor, in ascending order.
    ///
    /// Uses a composite `(timestamp, message_id)` cursor to ensure stable
    /// pagination even when multiple messages share the same timestamp.
    ///
    /// Returns `(messages, has_older)` where `has_older` indicates more messages
    /// exist before the returned window.
    pub(crate) async fn load_before(
        mut connection: impl ReadConnection,
        chat_id: ChatId,
        before: TimeStamp,
        before_id: MessageId,
        limit: u32,
    ) -> sqlx::Result<(Vec<ChatMessage>, bool)> {
        let fetch_limit = limit + 1;
        let mut messages: Vec<ChatMessage> = query_as!(
            SqlChatMessage,
            r#"
            SELECT
                message_id AS "message_id: _",
                mimi_id AS "mimi_id: _",
                chat_id AS "chat_id: _",
                timestamp AS "timestamp: _",
                sender_user_uuid AS "sender_user_uuid: _",
                sender_user_domain AS "sender_user_domain: _",
                content AS "content: _",
                sent,
                status,
                edited_at AS "edited_at: _",
                b.user_uuid IS NOT NULL AS "is_blocked!: _",
                in_reply_to_mimi_id AS "in_reply_to_mimi_id: _",
                mentions_me
            FROM message
            LEFT JOIN blocked_contact b ON b.user_uuid = sender_user_uuid
                AND b.user_domain = sender_user_domain
            WHERE chat_id = ?1 AND (timestamp, message_id) < (?2, ?3)
            ORDER BY timestamp DESC, message_id DESC
            LIMIT ?4"#,
            chat_id,
            before,
            before_id,
            fetch_limit,
        )
        .fetch(connection.as_mut())
        .filter_map(Self::decode_row)
        .collect::<sqlx::Result<Vec<_>>>()
        .await?;

        let has_older = Self::trim_sentinel(&mut messages, limit, true);
        let messages = messages.with_loaded_in_reply_to(&mut connection).await?;
        Ok((messages, has_older))
    }

    /// Load messages after (newer than) the given cursor, in ascending order.
    ///
    /// Uses a composite `(timestamp, message_id)` cursor to ensure stable
    /// pagination even when multiple messages share the same timestamp.
    ///
    /// Returns `(messages, has_newer)` where `has_newer` indicates more messages
    /// exist after the returned window.
    pub(crate) async fn load_after(
        mut connection: impl ReadConnection,
        chat_id: ChatId,
        after: TimeStamp,
        after_id: MessageId,
        limit: u32,
    ) -> sqlx::Result<(Vec<ChatMessage>, bool)> {
        let fetch_limit = limit + 1;
        let mut messages: Vec<ChatMessage> = query_as!(
            SqlChatMessage,
            r#"
            SELECT
                message_id AS "message_id: _",
                mimi_id AS "mimi_id: _",
                chat_id AS "chat_id: _",
                timestamp AS "timestamp: _",
                sender_user_uuid AS "sender_user_uuid: _",
                sender_user_domain AS "sender_user_domain: _",
                content AS "content: _",
                sent,
                status,
                edited_at AS "edited_at: _",
                b.user_uuid IS NOT NULL AS "is_blocked!: _",
                in_reply_to_mimi_id AS "in_reply_to_mimi_id: _",
                mentions_me
            FROM message
            LEFT JOIN blocked_contact b ON b.user_uuid = sender_user_uuid
                AND b.user_domain = sender_user_domain
            WHERE chat_id = ?1 AND (timestamp, message_id) > (?2, ?3)
            ORDER BY timestamp ASC, message_id ASC
            LIMIT ?4"#,
            chat_id,
            after,
            after_id,
            fetch_limit,
        )
        .fetch(connection.as_mut())
        .filter_map(Self::decode_row)
        .collect::<sqlx::Result<Vec<_>>>()
        .await?;

        let has_newer = Self::trim_sentinel(&mut messages, limit, false);
        let messages = messages.with_loaded_in_reply_to(&mut connection).await?;
        Ok((messages, has_newer))
    }

    /// Load messages starting from (inclusive) an anchor, in ascending order.
    ///
    /// Uses a composite `(timestamp, message_id)` cursor with `>=` so the
    /// anchor message itself is included.
    ///
    /// Returns `(messages, has_newer)`.
    pub(crate) async fn load_starting_from(
        mut connection: impl ReadConnection,
        chat_id: ChatId,
        from: TimeStamp,
        from_id: MessageId,
        limit: u32,
    ) -> sqlx::Result<(Vec<ChatMessage>, bool)> {
        let fetch_limit = limit + 1;
        let mut messages: Vec<ChatMessage> = query_as!(
            SqlChatMessage,
            r#"
            SELECT
                message_id AS "message_id: _",
                mimi_id AS "mimi_id: _",
                chat_id AS "chat_id: _",
                timestamp AS "timestamp: _",
                sender_user_uuid AS "sender_user_uuid: _",
                sender_user_domain AS "sender_user_domain: _",
                content AS "content: _",
                sent,
                status,
                edited_at AS "edited_at: _",
                b.user_uuid IS NOT NULL AS "is_blocked!: _",
                in_reply_to_mimi_id AS "in_reply_to_mimi_id: _",
                mentions_me
            FROM message
            LEFT JOIN blocked_contact b ON b.user_uuid = sender_user_uuid
                AND b.user_domain = sender_user_domain
            WHERE chat_id = ?1 AND (timestamp, message_id) >= (?2, ?3)
            ORDER BY timestamp ASC, message_id ASC
            LIMIT ?4"#,
            chat_id,
            from,
            from_id,
            fetch_limit,
        )
        .fetch(connection.as_mut())
        .filter_map(Self::decode_row)
        .collect::<sqlx::Result<Vec<_>>>()
        .await?;

        let has_newer = Self::trim_sentinel(&mut messages, limit, false);
        let messages = messages.with_loaded_in_reply_to(&mut connection).await?;
        Ok((messages, has_newer))
    }

    /// Load messages around an anchor, in ascending order.
    ///
    /// Uses a composite `(timestamp, message_id)` cursor. The anchor message
    /// itself is included in the backward half (uses `<=`).
    ///
    /// Returns `(messages, has_older, has_newer)`.
    pub(crate) async fn load_around(
        mut connection: impl ReadConnection,
        chat_id: ChatId,
        anchor: TimeStamp,
        anchor_id: MessageId,
        half_limit: u32,
    ) -> sqlx::Result<(Vec<ChatMessage>, bool, bool)> {
        let fetch_half = half_limit + 1;

        // Backward half: includes the anchor message
        let mut backward: Vec<ChatMessage> = query_as!(
            SqlChatMessage,
            r#"
            SELECT
                message_id AS "message_id: _",
                mimi_id AS "mimi_id: _",
                chat_id AS "chat_id: _",
                timestamp AS "timestamp: _",
                sender_user_uuid AS "sender_user_uuid: _",
                sender_user_domain AS "sender_user_domain: _",
                content AS "content: _",
                sent,
                status,
                edited_at AS "edited_at: _",
                b.user_uuid IS NOT NULL AS "is_blocked!: _",
                in_reply_to_mimi_id AS "in_reply_to_mimi_id: _",
                mentions_me
            FROM message
            LEFT JOIN blocked_contact b ON b.user_uuid = sender_user_uuid
                AND b.user_domain = sender_user_domain
            WHERE chat_id = ?1 AND (timestamp, message_id) <= (?2, ?3)
            ORDER BY timestamp DESC, message_id DESC
            LIMIT ?4"#,
            chat_id,
            anchor,
            anchor_id,
            fetch_half,
        )
        .fetch(connection.as_mut())
        .filter_map(Self::decode_row)
        .collect::<sqlx::Result<Vec<_>>>()
        .await?;

        let has_older = Self::trim_sentinel(&mut backward, half_limit, true);

        // Forward half: messages after the anchor
        let mut forward: Vec<ChatMessage> = query_as!(
            SqlChatMessage,
            r#"
            SELECT
                message_id AS "message_id: _",
                mimi_id AS "mimi_id: _",
                chat_id AS "chat_id: _",
                timestamp AS "timestamp: _",
                sender_user_uuid AS "sender_user_uuid: _",
                sender_user_domain AS "sender_user_domain: _",
                content AS "content: _",
                sent,
                status,
                edited_at AS "edited_at: _",
                b.user_uuid IS NOT NULL AS "is_blocked!: _",
                in_reply_to_mimi_id AS "in_reply_to_mimi_id: _",
                mentions_me
            FROM message
            LEFT JOIN blocked_contact b ON b.user_uuid = sender_user_uuid
                AND b.user_domain = sender_user_domain
            WHERE chat_id = ?1 AND (timestamp, message_id) > (?2, ?3)
            ORDER BY timestamp ASC, message_id ASC
            LIMIT ?4"#,
            chat_id,
            anchor,
            anchor_id,
            fetch_half,
        )
        .fetch(connection.as_mut())
        .filter_map(Self::decode_row)
        .collect::<sqlx::Result<Vec<_>>>()
        .await?;

        let has_newer = Self::trim_sentinel(&mut forward, half_limit, false);

        backward.append(&mut forward);
        let messages = backward.with_loaded_in_reply_to(&mut connection).await?;
        Ok((messages, has_older, has_newer))
    }

    /// Load the first unread content message in a chat after `last_read`.
    ///
    /// Only considers messages with a sender (excludes system/event
    /// messages) and skips own messages.
    pub(crate) async fn first_unread_message(
        mut connection: impl ReadConnection,
        chat_id: ChatId,
        last_read: TimeStamp,
        own_user: &UserId,
    ) -> sqlx::Result<Option<ChatMessage>> {
        let (own_user_uuid, own_user_domain) = own_user.clone().into_parts();
        query_as!(
            SqlChatMessage,
            r#"SELECT
                message_id AS "message_id: _",
                mimi_id AS "mimi_id: _",
                chat_id AS "chat_id: _",
                timestamp AS "timestamp: _",
                sender_user_uuid AS "sender_user_uuid: _",
                sender_user_domain AS "sender_user_domain: _",
                content AS "content: _",
                sent,
                status,
                edited_at AS "edited_at: _",
                b.user_uuid IS NOT NULL AS "is_blocked!: _",
                in_reply_to_mimi_id AS "in_reply_to_mimi_id: _",
                mentions_me
            FROM message
            LEFT JOIN blocked_contact b ON b.user_uuid = sender_user_uuid
                AND b.user_domain = sender_user_domain
            WHERE chat_id = ?1
                AND timestamp > ?2
                AND sender_user_uuid IS NOT NULL
                AND (sender_user_uuid != ?3 OR sender_user_domain != ?4)
            ORDER BY timestamp ASC, message_id ASC
            LIMIT 1"#,
            chat_id,
            last_read,
            own_user_uuid,
            own_user_domain,
        )
        .fetch_optional(connection.as_mut())
        .await?
        .map(ChatMessage::from)
        .with_loaded_in_reply_to(&mut connection)
        .await
    }

    /// Load the newest messages (incl. system messages) in a chat since (exclusive) `since`, in
    /// ascending order, capped at `limit` excluding deleted messages.
    pub(crate) async fn load_newest_since(
        mut connection: impl ReadConnection,
        chat_id: ChatId,
        since: DateTime<Utc>,
        limit: u32,
    ) -> sqlx::Result<Vec<ChatMessage>> {
        let excluded_status: u8 = MessageStatus::Deleted.into();
        let mut messages: Vec<ChatMessage> = query_as!(
            SqlChatMessage,
            r#"SELECT
                message_id AS "message_id: _",
                mimi_id AS "mimi_id: _",
                chat_id AS "chat_id: _",
                timestamp AS "timestamp: _",
                sender_user_uuid AS "sender_user_uuid: _",
                sender_user_domain AS "sender_user_domain: _",
                content AS "content: _",
                sent,
                status,
                edited_at AS "edited_at: _",
                b.user_uuid IS NOT NULL AS "is_blocked!: _",
                in_reply_to_mimi_id AS "in_reply_to_mimi_id: _",
                mentions_me
            FROM message
            LEFT JOIN blocked_contact b ON b.user_uuid = sender_user_uuid
                AND b.user_domain = sender_user_domain
            WHERE chat_id = ?1 AND timestamp > ?2 AND status != ?4
            ORDER BY timestamp DESC, message_id DESC
            LIMIT ?3"#,
            chat_id,
            since,
            limit,
            excluded_status,
        )
        .fetch(connection.as_mut())
        .filter_map(Self::decode_row)
        .collect::<sqlx::Result<Vec<_>>>()
        .await?;

        messages.reverse();
        messages.with_loaded_in_reply_to(&mut connection).await
    }

    /// Loads the mentions of a message, captured when it was received, sent or
    /// edited.
    async fn load_mentions(
        mut connection: impl ReadConnection,
        message_id: MessageId,
    ) -> sqlx::Result<Vec<UserId>> {
        let mentions = query_as!(
            SqlMention,
            r#"SELECT
                user_uuid AS "user_uuid: _",
                user_domain AS "user_domain: _"
            FROM message_mention
            WHERE message_id = ?
            ORDER BY position"#,
            message_id
        )
        .fetch_all(connection.as_mut())
        .await?;
        Ok(mentions.into_iter().map(From::from).collect())
    }

    /// Augments a loaded chat message with lazily-loaded data: the referenced
    /// reply (if any), the reactions on this message and the mentions
    /// captured when the message was received, sent or edited.
    async fn augment(&mut self, mut connection: impl ReadConnection) -> sqlx::Result<()> {
        if let Some((mimi_id, message)) = self.in_reply_to.as_mut() {
            *message = InReplyToMessage::load(&mut connection, mimi_id).await?;
        }

        // Only an edited message has an edit history.
        if self.edited_at().is_some() {
            self.edit_count = MessageEdit::count_by_message_id(&mut connection, self.id()).await?;
        }

        self.timestamped_message.mentions =
            Self::load_mentions(&mut connection, self.message_id).await?;

        if let Some(mimi_id) = self.message().mimi_id().copied() {
            self.reactions = Reaction::load_by_target(&mut connection, &mimi_id)
                .await?
                .into_iter()
                .fold(IndexMap::new(), |mut reactions, reaction| {
                    reactions
                        .entry(reaction.emoji)
                        .or_default()
                        .push(reaction.sender);
                    reactions
                });
        }

        Ok(())
    }

    fn stored_mimi_id(&self) -> Option<&MimiId> {
        match &self.timestamped_message.message {
            Message::Content(content_message) => content_message.mimi_id(),
            Message::Event(_) => self.event_mimi_id.as_ref(),
        }
    }

    pub(crate) async fn store(&self, mut connection: impl WriteConnection) -> anyhow::Result<()> {
        let (sender_uuid, sender_domain) = match &self.timestamped_message.message {
            Message::Content(content_message) => (
                Some(content_message.sender.uuid()),
                Some(content_message.sender.domain()),
            ),
            Message::Event(_) => (None, None),
        };
        let mimi_id = self.stored_mimi_id();
        let event_id = match &self.timestamped_message.message {
            Message::Event(EventMessage::System(system_message)) => {
                let group_id = Chat::load_group_id(&mut connection, self.chat_id)
                    .await?
                    .with_context(|| format!("No chat for system message in {}", self.chat_id))?;
                system_message.event_id(&group_id, self.timestamped_message.timestamp)
            }
            Message::Event(EventMessage::Error(_)) | Message::Content(_) => None,
        };
        let content = match &self.timestamped_message.message {
            Message::Content(content_message) => {
                VersionedMessage::from_mimi_content(&content_message.content)?
            }
            Message::Event(event_message) => VersionedMessage::from_event_message(event_message)?,
        };
        let content = BlobEncoded(&content);
        let sent = match &self.timestamped_message.message {
            Message::Content(content_message) => content_message.sent,
            Message::Event(_) => true,
        };
        let in_reply_to_mimi_id = self
            .timestamped_message
            .message
            .mimi_content()
            .and_then(|content| content.in_reply_to)
            .map(MimiId::from);
        let in_reply_to_mimi_id = in_reply_to_mimi_id.as_ref();
        let mentions_me = self.timestamped_message.mentions_me;

        query!(
            "INSERT INTO message (
                message_id,
                mimi_id,
                event_id,
                chat_id,
                in_reply_to_mimi_id,
                timestamp,
                sender_user_uuid,
                sender_user_domain,
                content,
                sent,
                mentions_me
            ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
            self.message_id,
            mimi_id,
            event_id.as_ref(),
            self.chat_id,
            in_reply_to_mimi_id,
            self.timestamped_message.timestamp,
            sender_uuid,
            sender_domain,
            content,
            sent,
            mentions_me,
        )
        .execute(connection.as_mut())
        .await?;

        self.insert_mentions(&mut connection).await?;

        connection
            .notifier()
            .add(self.message_id)
            .update(self.chat_id);
        Ok(())
    }

    async fn insert_mentions(&self, mut connection: impl WriteConnection) -> sqlx::Result<()> {
        for (position, member) in self.timestamped_message.mentions.iter().enumerate() {
            let position = position as i64;
            let (uuid, domain) = member.clone().into_parts();
            query!(
                "INSERT INTO message_mention (
                    message_id,
                    position,
                    user_uuid,
                    user_domain
                )
                VALUES (?, ?, ?, ?)",
                self.message_id,
                position,
                uuid,
                domain,
            )
            .execute(connection.as_mut())
            .await?;
        }
        Ok(())
    }

    pub(crate) async fn update(&self, mut connection: impl WriteConnection) -> anyhow::Result<()> {
        let mimi_id = self.stored_mimi_id();
        let content = match &self.timestamped_message.message {
            Message::Content(content_message) => {
                VersionedMessage::from_mimi_content(&content_message.content)?
            }
            Message::Event(event_message) => VersionedMessage::from_event_message(event_message)?,
        };
        let content = BlobEncoded(&content);
        let sent = match &self.timestamped_message.message {
            Message::Content(content_message) => content_message.sent,
            Message::Event(_) => true,
        };
        let edited_at = self.edited_at();
        let status: u8 = self.status().into();
        let message_id = self.id();
        let mentions_me = self.timestamped_message.mentions_me;

        query!(
            "UPDATE message
            SET
                mimi_id = ?,
                timestamp = ?,
                content = ?,
                sent = ?,
                edited_at = ?,
                status = ?,
                mentions_me = ?
            WHERE message_id = ?",
            mimi_id,
            self.timestamped_message.timestamp,
            content,
            sent,
            edited_at,
            status,
            mentions_me,
            message_id,
        )
        .execute(connection.as_mut())
        .await?;

        connection.notifier().update(self.id());
        connection.notifier().update(self.chat_id);
        Ok(())
    }

    /// Replaces the stored mentions with the mentions of this message.
    ///
    /// Only edits and deletes change the mentions of a stored message. We keep
    /// this out of [`Self::update`], which would otherwise wipe the mentions of
    /// a message that was loaded without them.
    pub(crate) async fn replace_mentions(
        &self,
        mut connection: impl WriteConnection,
    ) -> sqlx::Result<()> {
        query!(
            "DELETE FROM message_mention WHERE message_id = ?",
            self.message_id,
        )
        .execute(connection.as_mut())
        .await?;
        self.insert_mentions(connection).await
    }

    /// Delete a message from the database.
    ///
    /// This removes the message row entirely. This will also remove associated
    /// edit history and status records via foreign key cascade.
    pub(crate) async fn delete(
        mut connection: impl WriteConnection,
        message_id: MessageId,
    ) -> sqlx::Result<()> {
        let chat_id = query_as!(
            ChatId,
            "DELETE FROM message WHERE message_id = ? RETURNING chat_id AS 'uuid: _'",
            message_id
        )
        .fetch_optional(connection.as_mut())
        .await?;

        let notifier = connection.notifier();
        if let Some(chat_id) = chat_id {
            notifier.remove(message_id);
            notifier.update(chat_id);
        }
        Ok(())
    }

    /// Set the message's sent status in the database and update the message's timestamp.
    pub(super) async fn update_sent_status(
        mut connection: impl WriteConnection,
        message_id: MessageId,
        timestamp: TimeStamp,
        sent: bool,
    ) -> sqlx::Result<()> {
        let res = query!(
            "UPDATE message SET timestamp = ?, sent = ? WHERE message_id = ?",
            timestamp,
            sent,
            message_id,
        )
        .execute(connection.as_mut())
        .await?;
        if res.rows_affected() == 1 {
            connection.notifier().update(message_id);
        }
        Ok(())
    }

    pub(super) async fn update_edited_at(
        mut connection: impl WriteConnection,
        message_id: MessageId,
        edited_at: TimeStamp,
    ) -> sqlx::Result<()> {
        let res = query!(
            "UPDATE message SET edited_at = ? WHERE message_id = ?",
            edited_at,
            message_id,
        )
        .execute(connection.as_mut())
        .await?;
        if res.rows_affected() == 1 {
            connection.notifier().update(message_id);
        }
        Ok(())
    }

    /// Get the last message in the chat.
    pub(crate) async fn last_message(
        mut connection: impl ReadConnection,
        chat_id: ChatId,
    ) -> sqlx::Result<Option<Self>> {
        query_as!(
            SqlChatMessage,
            r#"SELECT
                message_id AS "message_id: _",
                mimi_id AS "mimi_id: _",
                chat_id AS "chat_id: _",
                timestamp AS "timestamp: _",
                sender_user_uuid AS "sender_user_uuid: _",
                sender_user_domain AS "sender_user_domain: _",
                content AS "content: _",
                sent,
                status,
                edited_at AS "edited_at: _",
                b.user_uuid IS NOT NULL AS "is_blocked!: _",
                in_reply_to_mimi_id AS "in_reply_to_mimi_id: _",
                mentions_me
            FROM message
            LEFT JOIN blocked_contact b ON b.user_uuid = sender_user_uuid
                AND b.user_domain = sender_user_domain
            WHERE chat_id = ?
            ORDER BY timestamp DESC LIMIT 1"#,
            chat_id,
        )
        .fetch_optional(connection.as_mut())
        .await?
        .map(ChatMessage::from)
        .with_loaded_in_reply_to(&mut connection)
        .await
    }

    /// The last message of each of the chats with the given ids, with its
    /// mentions, for a preview.
    ///
    /// Unlike [`Self::last_message`], it loads neither the reply, nor the
    /// reactions, nor the edit count. A chat without messages has no entry.
    pub(crate) async fn last_message_previews(
        mut connection: impl ReadConnection,
        chat_ids: &[ChatId],
    ) -> sqlx::Result<HashMap<ChatId, Self>> {
        let ids = json_id_set(chat_ids.iter().map(|id| id.uuid.as_bytes()));
        let mut messages: Vec<ChatMessage> = query_as!(
            SqlChatMessage,
            r#"SELECT
                m.message_id AS "message_id: _",
                m.mimi_id AS "mimi_id: _",
                m.chat_id AS "chat_id: _",
                m.timestamp AS "timestamp: _",
                m.sender_user_uuid AS "sender_user_uuid: _",
                m.sender_user_domain AS "sender_user_domain: _",
                m.content AS "content: _",
                m.sent,
                m.status,
                m.edited_at AS "edited_at: _",
                b.user_uuid IS NOT NULL AS "is_blocked!: _",
                m.in_reply_to_mimi_id AS "in_reply_to_mimi_id: _",
                m.mentions_me
            FROM json_each(?) j
            INNER JOIN message m ON m.message_id = (
                SELECT message_id FROM message
                WHERE chat_id = unhex(j.value)
                ORDER BY timestamp DESC LIMIT 1
            )
            LEFT JOIN blocked_contact b ON b.user_uuid = m.sender_user_uuid
                AND b.user_domain = m.sender_user_domain"#,
            ids,
        )
        .fetch_all(connection.as_mut())
        .await?
        .into_iter()
        .map(ChatMessage::from)
        .collect();

        let message_ids = json_id_set(messages.iter().map(|m| m.message_id.uuid.as_bytes()));
        let rows = query!(
            r#"SELECT
                message_id AS "message_id: MessageId",
                user_uuid AS "user_uuid: Uuid",
                user_domain AS "user_domain: Fqdn"
            FROM message_mention
            WHERE message_id IN (SELECT unhex(value) FROM json_each(?))
            ORDER BY message_id, position"#,
            message_ids,
        )
        .fetch_all(connection.as_mut())
        .await?;
        let mut mentions: HashMap<MessageId, Vec<UserId>> = HashMap::new();
        for row in rows {
            mentions
                .entry(row.message_id)
                .or_default()
                .push(UserId::new(row.user_uuid, row.user_domain));
        }
        for message in &mut messages {
            message.timestamped_message.mentions =
                mentions.remove(&message.message_id).unwrap_or_default();
        }

        Ok(messages
            .into_iter()
            .map(|message| (message.chat_id, message))
            .collect())
    }

    /// Get the last message in the chat, if it is a system message.
    pub(crate) async fn last_system_message(
        connection: impl ReadConnection,
        chat_id: ChatId,
    ) -> sqlx::Result<Option<SystemMessage>> {
        let last = Self::last_message(connection, chat_id).await?;
        Ok(last.and_then(|message| match message.into_message() {
            Message::Event(EventMessage::System(system)) => Some(system),
            Message::Event(EventMessage::Error(_)) | Message::Content(_) => None,
        }))
    }

    /// The time of the oldest message in the chat.
    pub(crate) async fn first_timestamp(
        mut connection: impl ReadConnection,
        chat_id: ChatId,
    ) -> sqlx::Result<Option<DateTime<Utc>>> {
        query_scalar!(
            r#"SELECT MIN(timestamp) AS "timestamp: DateTime<Utc>" FROM message WHERE chat_id = ?"#,
            chat_id
        )
        .fetch_one(connection.as_mut())
        .await
    }

    /// Get the last content message in the chat which is owned by the given user.
    pub(crate) async fn last_content_message_by_user(
        mut connection: impl ReadConnection,
        chat_id: ChatId,
        user_id: &UserId,
    ) -> sqlx::Result<Option<Self>> {
        let user_uuid = user_id.uuid();
        let user_domain = user_id.domain();
        query_as!(
            SqlChatMessage,
            r#"SELECT
                message_id AS "message_id: _",
                chat_id AS "chat_id: _",
                mimi_id AS "mimi_id: _",
                timestamp AS "timestamp: _",
                sender_user_uuid AS "sender_user_uuid: _",
                sender_user_domain AS "sender_user_domain: _",
                content AS "content: _",
                sent,
                status,
                edited_at AS "edited_at: _",
                b.user_uuid IS NOT NULL AS "is_blocked!: _",
                in_reply_to_mimi_id AS "in_reply_to_mimi_id: _",
                mentions_me
            FROM message
            LEFT JOIN blocked_contact b ON b.user_uuid = sender_user_uuid
                AND b.user_domain = sender_user_domain
            WHERE chat_id = ?
                AND sender_user_uuid = ?
                AND sender_user_domain = ?
            ORDER BY timestamp DESC LIMIT 1"#,
            chat_id,
            user_uuid,
            user_domain,
        )
        .fetch_optional(connection.as_mut())
        .await?
        .map(ChatMessage::from)
        .with_loaded_in_reply_to(&mut connection)
        .await
    }

    pub(crate) async fn redact_all_in_reply_to_mimi_ids(
        mut connection: impl WriteConnection,
        original_message_id: &MessageId,
        original_mimi_id: &MimiId,
        replaces: &MimiId,
    ) -> sqlx::Result<Vec<MessageId>> {
        query_scalar!(
            r#"
            WITH target_mimi_ids AS(
                SELECT mimi_id FROM message_edit WHERE message_id = ?
                UNION ALL
                SELECT ?
            )
            UPDATE message
            SET in_reply_to_mimi_id = ?
            WHERE in_reply_to_mimi_id IN (SELECT * FROM target_mimi_ids)
            RETURNING message_id AS "message_id: _"
            "#,
            original_message_id,
            original_mimi_id,
            replaces
        )
        .fetch_all(connection.as_mut())
        .await
    }

    /// Drop the message's own reply reference.
    pub(crate) async fn clear_in_reply_to(
        mut connection: impl WriteConnection,
        message_id: MessageId,
    ) -> sqlx::Result<()> {
        query!(
            "UPDATE message SET in_reply_to_mimi_id = NULL WHERE message_id = ?",
            message_id,
        )
        .execute(connection.as_mut())
        .await?;
        Ok(())
    }

    /// Load all messages still carrying an edit timestamp.
    ///
    /// Runs as a code migration before the `mentions_me` column exists, so it
    /// must not read that column.
    pub(crate) async fn load_all_edited(
        mut connection: impl ReadConnection,
    ) -> sqlx::Result<Vec<Self>> {
        query_as!(
            SqlChatMessage,
            r#"SELECT
                message_id AS "message_id: _",
                mimi_id AS "mimi_id: _",
                chat_id AS "chat_id: _",
                timestamp AS "timestamp: _",
                sender_user_uuid AS "sender_user_uuid: _",
                sender_user_domain AS "sender_user_domain: _",
                content AS "content: _",
                sent,
                status,
                edited_at AS "edited_at: _",
                b.user_uuid IS NOT NULL AS "is_blocked!: _",
                in_reply_to_mimi_id AS "in_reply_to_mimi_id: _",
                FALSE AS "mentions_me!: bool"
            FROM message
            LEFT JOIN blocked_contact b ON b.user_uuid = sender_user_uuid
                AND b.user_domain = sender_user_domain
            WHERE edited_at IS NOT NULL
            "#,
        )
        .fetch_all(connection.as_mut())
        .await
        .map(|records| records.into_iter().map(ChatMessage::from).collect())
    }

    /// Reset a placeholder row left behind by an older client version: a
    /// deletion stamps no edit time, and the status must report the deletion
    /// again after a peer's status report overwrote it.
    pub(crate) async fn mark_deleted(
        mut connection: impl WriteConnection,
        message_id: MessageId,
    ) -> sqlx::Result<()> {
        let status: u8 = MessageStatus::Deleted.into();
        query!(
            "UPDATE message SET status = ?, edited_at = NULL WHERE message_id = ?",
            status,
            message_id,
        )
        .execute(connection.as_mut())
        .await?;
        Ok(())
    }

    pub(crate) async fn load_message_ids_in_reply_to_mimi_id(
        mut connection: impl ReadConnection,
        mimi_id: &MimiId,
    ) -> sqlx::Result<Vec<MessageId>> {
        query_as!(
            MessageId,
            r#"SELECT message_id AS 'uuid: _' FROM message WHERE in_reply_to_mimi_id = ?"#,
            mimi_id
        )
        .fetch_all(connection.as_mut())
        .await
    }
}

#[derive(Debug)]
struct SqlInReplyToMessage {
    message_id: MessageId,
    sender_user_uuid: Option<Uuid>,
    sender_user_domain: Option<Fqdn>,
    content: Option<BlobDecoded<VersionedMessage>>,
}

impl From<SqlInReplyToMessage> for Option<InReplyToMessage> {
    fn from(
        SqlInReplyToMessage {
            message_id,
            sender_user_uuid,
            sender_user_domain,
            content,
        }: SqlInReplyToMessage,
    ) -> Self {
        Some(InReplyToMessage {
            message_id,
            sender: UserId::new(sender_user_uuid?, sender_user_domain?),
            mimi_content: content.and_then(|BlobDecoded(c)| c.to_mimi_content().ok()),
            attachments: MessageAttachments::new(message_id, Vec::new()),
            mentions: Vec::new(),
        })
    }
}

/// Small trait to be able to augment the result of a sqlx::fetch operation on ChatMessage
trait SqlChatMessageExt
where
    Self: Sized,
{
    async fn with_loaded_in_reply_to(self, c: impl ReadConnection) -> sqlx::Result<Self>;
}

impl SqlChatMessageExt for &mut ChatMessage {
    async fn with_loaded_in_reply_to(self, connection: impl ReadConnection) -> sqlx::Result<Self> {
        self.augment(connection).await?;
        Ok(self)
    }
}

impl SqlChatMessageExt for Vec<ChatMessage> {
    async fn with_loaded_in_reply_to(
        mut self,
        mut connection: impl ReadConnection,
    ) -> sqlx::Result<Self> {
        for message in &mut self {
            if let Err(error) = message.augment(&mut connection).await {
                error!(%error, "failed to load reply/reactions for message");
            }
        }
        Ok(self)
    }
}

impl SqlChatMessageExt for Option<ChatMessage> {
    async fn with_loaded_in_reply_to(
        mut self,
        connection: impl ReadConnection,
    ) -> sqlx::Result<Self> {
        if let Some(chat_message) = self.as_mut() {
            chat_message.augment(connection).await?;
        }

        Ok(self)
    }
}

impl InReplyToMessage {
    pub(crate) async fn load(
        mut connection: impl ReadConnection,
        mimi_id: &MimiId,
    ) -> sqlx::Result<Option<Self>> {
        let mimi_id = mimi_id.as_slice();

        // Try to load the message that was replied to
        let in_reply_to_message: Option<InReplyToMessage> = if let Some(in_reply_to_message) =
            query_as!(
                SqlInReplyToMessage,
                r#"
            SELECT
                message_id AS "message_id: _",
                sender_user_uuid AS "sender_user_uuid: _",
                sender_user_domain AS "sender_user_domain: _",
                content AS "content: _"
            FROM message
            WHERE mimi_id = ?
            "#,
                mimi_id,
            )
            .fetch_optional(connection.as_mut())
            .await?
        {
            in_reply_to_message.into()
        }
        // If we didn't find it, try to load a message edit (previous version)
        else if let Some(in_reply_to_message) = query_as!(
            SqlInReplyToMessage,
            r#"
            SELECT
                me.message_id AS "message_id: _",
                m.sender_user_uuid AS "sender_user_uuid: _",
                m.sender_user_domain AS "sender_user_domain: _",
                me.content AS "content: _"
            FROM message_edit me
            LEFT JOIN message m ON m.message_id = me.message_id
            WHERE me.mimi_id = ?
            "#,
            mimi_id,
        )
        .fetch_optional(connection.as_mut())
        .await?
        {
            in_reply_to_message.into()
        } else {
            None
        };

        let Some(mut in_reply_to_message) = in_reply_to_message else {
            return Ok(None);
        };

        in_reply_to_message.attachments = MessageAttachmentRecord::load_infos_by_message_id(
            &mut connection,
            in_reply_to_message.message_id,
        )
        .await?;
        in_reply_to_message.mentions =
            ChatMessage::load_mentions(&mut connection, in_reply_to_message.message_id).await?;

        Ok(Some(in_reply_to_message))
    }
}

/// Derives the event IDs of the system messages stored before messages had
/// one.
pub(crate) async fn backfill_event_ids(mut connection: impl WriteConnection) -> anyhow::Result<()> {
    let rows = query!(
        r#"SELECT
            m.message_id AS "message_id: MessageId",
            m.timestamp AS "timestamp: TimeStamp",
            m.content,
            c.group_id
        FROM message m
        INNER JOIN chat c ON c.chat_id = m.chat_id
        WHERE m.sender_user_uuid IS NULL"#
    )
    .fetch_all(connection.as_mut())
    .await?;
    for row in rows {
        // Decoding in the query would fail the whole migration on one bad row.
        let decoded = PersistenceCodec::from_slice::<VersionedMessage>(&row.content)
            .map_err(anyhow::Error::from)
            .and_then(|message| message.to_event_message());
        let event_message = match decoded {
            Ok(event_message) => event_message,
            Err(error) => {
                warn!(%error, message_id = %row.message_id, "Skipping an undecodable system message");
                continue;
            }
        };
        let EventMessage::System(system_message) = event_message else {
            continue;
        };
        let group_id = GroupId::from_slice(&row.group_id);
        let Some(event_id) = system_message.event_id(&group_id, row.timestamp) else {
            continue;
        };
        query!(
            "UPDATE message SET event_id = ? WHERE message_id = ?",
            &event_id,
            row.message_id,
        )
        .execute(connection.as_mut())
        .await?;
    }
    Ok(())
}

#[cfg(test)]
pub(crate) mod tests {
    use std::sync::LazyLock;

    use aircommon::{
        identifiers::{Fqdn, UserId},
        time::TimeStamp,
    };
    use chrono::Utc;
    use mimi_content::MimiContent;
    use openmls::group::GroupId;
    use sqlx::SqlitePool;

    use crate::{
        Chat, ContentMessage, Message, MessageId, SystemMessage,
        chats::persistence::tests::test_chat,
        clients::attachment::persistence::test::test_attachment_record, db::access::DbAccess,
    };

    use super::*;

    pub(crate) fn test_chat_message(chat_id: ChatId) -> ChatMessage {
        test_chat_message_with_salt(chat_id, [0; 16])
    }

    pub(crate) fn test_chat_message_with_salt(chat_id: ChatId, salt: [u8; 16]) -> ChatMessage {
        test_chat_message_at(chat_id, salt, Utc::now().into())
    }

    pub(crate) fn test_chat_message_at(
        chat_id: ChatId,
        salt: [u8; 16],
        timestamp: TimeStamp,
    ) -> ChatMessage {
        test_chat_message_from(
            chat_id,
            salt,
            timestamp,
            UserId::random("localhost".parse().unwrap()),
        )
    }

    pub(crate) fn test_chat_message_from(
        chat_id: ChatId,
        salt: [u8; 16],
        timestamp: TimeStamp,
        sender: UserId,
    ) -> ChatMessage {
        let chat_message_id = MessageId::random();
        let message = Message::Content(Box::new(ContentMessage::new(
            sender,
            false,
            MimiContent::simple_markdown_message("Hello world!".to_string(), salt),
            &GroupId::from_slice(&[0]),
        )));
        let timestamped_message = TimestampedMessage {
            timestamp,
            message,
            mentions_me: false,
            mentions: Vec::new(),
        };
        ChatMessage {
            message_id: chat_message_id,
            chat_id,
            timestamped_message,
            status: MessageStatus::Unread,
            in_reply_to: None,
            event_mimi_id: None,
            reactions: IndexMap::new(),
            edit_count: 0,
        }
    }

    /// Stores a content message by `sender` with the text `v0`.
    pub(crate) async fn store_test_chat_message(
        pool: &DbAccess,
        chat: &Chat,
        sender: &UserId,
        sent: bool,
        sent_at: TimeStamp,
    ) -> anyhow::Result<ChatMessage> {
        let message = ChatMessage::new_for_test(
            chat.id(),
            MessageId::random(),
            sent_at,
            ContentMessage::new(
                sender.clone(),
                sent,
                MimiContent::simple_markdown_message("v0".to_owned(), [0; 16]),
                chat.group_id(),
            ),
        );
        message.store(pool.write().await?).await?;
        Ok(message)
    }

    #[sqlx::test]
    async fn store_load(pool: SqlitePool) -> anyhow::Result<()> {
        let pool = DbAccess::for_tests(pool);

        let chat = test_chat();
        chat.store(pool.write().await?).await?;

        let message = test_chat_message(chat.id());

        message.store(pool.write().await?).await?;

        let mut connection = pool.write().await?;
        let mut txn = connection.begin().await?;
        let loaded = ChatMessage::load(&mut txn, message.id()).await?.unwrap();

        assert_eq!(loaded, message);

        Ok(())
    }

    #[sqlx::test]
    async fn store_load_mentions_me(pool: SqlitePool) -> anyhow::Result<()> {
        let pool = DbAccess::for_tests(pool);

        let chat = test_chat();
        chat.store(pool.write().await?).await?;

        let mut message = test_chat_message(chat.id());
        message.set_mentions_me(true);
        message.store(pool.write().await?).await?;

        let mut connection = pool.write().await?;
        let mut txn = connection.begin().await?;
        let loaded = ChatMessage::load(&mut txn, message.id()).await?.unwrap();
        assert!(loaded.mentions_me());
        assert_eq!(loaded, message);

        // The flag also round-trips through update()
        message.set_mentions_me(false);
        message.update(&mut txn).await?;
        let loaded = ChatMessage::load(&mut txn, message.id()).await?.unwrap();
        assert!(!loaded.mentions_me());

        Ok(())
    }

    #[sqlx::test]
    async fn store_load_mentions(pool: SqlitePool) -> anyhow::Result<()> {
        let pool = DbAccess::for_tests(pool);

        let chat = test_chat();
        chat.store(pool.write().await?).await?;

        let alice = UserId::random("localhost".parse().unwrap());
        let bob = UserId::random("localhost".parse().unwrap());
        let mut message = test_chat_message(chat.id());
        message.set_mentions(vec![alice.clone(), bob.clone()]);
        message.store(pool.write().await?).await?;

        let mut connection = pool.write().await?;
        let mut txn = connection.begin().await?;
        let loaded = ChatMessage::load(&mut txn, message.id()).await?.unwrap();
        assert_eq!(loaded.mentions(), [alice.clone(), bob.clone()]);
        assert_eq!(loaded, message);

        message.set_mentions(vec![bob.clone()]);
        message.replace_mentions(&mut txn).await?;
        let loaded = ChatMessage::load(&mut txn, message.id()).await?.unwrap();
        assert_eq!(loaded.mentions(), [bob]);

        Ok(())
    }

    #[sqlx::test]
    async fn update_keeps_mentions(pool: SqlitePool) -> anyhow::Result<()> {
        let pool = DbAccess::for_tests(pool);

        let chat = test_chat();
        chat.store(pool.write().await?).await?;

        let alice = UserId::random("localhost".parse().unwrap());
        let mut message = test_chat_message(chat.id());
        message.set_mentions(vec![alice.clone()]);
        message.store(pool.write().await?).await?;

        message.set_mentions(Vec::new());
        message.set_status(MessageStatus::Read);
        message.update(pool.write().await?).await?;

        let loaded = ChatMessage::load(pool.read().await?, message.id())
            .await?
            .unwrap();
        assert_eq!(loaded.status(), MessageStatus::Read);
        assert_eq!(loaded.mentions(), [alice]);

        Ok(())
    }

    #[sqlx::test]
    async fn in_reply_to_carries_attachment_infos(pool: SqlitePool) -> anyhow::Result<()> {
        let pool = DbAccess::for_tests(pool);

        let chat = test_chat();
        chat.store(pool.write().await?).await?;

        let original = test_chat_message(chat.id());
        original.store(pool.write().await?).await?;

        let record = test_attachment_record(original.id());
        record.store(pool.write().await?, None).await?;

        let mimi_id = *original.message().mimi_id().unwrap();

        let in_reply_to = InReplyToMessage::load(pool.read().await?, &mimi_id)
            .await?
            .unwrap();

        assert_eq!(in_reply_to.message_id, original.id());
        let [info] = in_reply_to.attachments.iter().collect::<Vec<_>>()[..] else {
            panic!("expected one attachment info");
        };
        assert_eq!(info.attachment_id, record.attachment_id);

        Ok(())
    }

    #[sqlx::test]
    async fn in_reply_to_carries_mentions(pool: SqlitePool) -> anyhow::Result<()> {
        let pool = DbAccess::for_tests(pool);

        let chat = test_chat();
        chat.store(pool.write().await?).await?;

        let alice = UserId::random("localhost".parse().unwrap());
        let bob = UserId::random("localhost".parse().unwrap());
        let mut original = test_chat_message(chat.id());
        original.set_mentions(vec![bob.clone(), alice.clone()]);
        original.store(pool.write().await?).await?;

        let mimi_id = *original.message().mimi_id().unwrap();
        let in_reply_to = InReplyToMessage::load(pool.read().await?, &mimi_id)
            .await?
            .unwrap();

        assert_eq!(in_reply_to.mentions, [bob, alice]);

        Ok(())
    }

    #[sqlx::test]
    async fn store_load_multiple(pool: SqlitePool) -> anyhow::Result<()> {
        let pool = DbAccess::for_tests(pool);
        let mut connection = pool.write().await?;
        let mut txn = connection.begin().await?;

        let chat = test_chat();
        chat.store(&mut txn).await?;

        let message_a = test_chat_message(chat.id());
        let message_b = test_chat_message(chat.id());

        message_a.store(&mut txn).await?;
        message_b.store(&mut txn).await?;

        let loaded = ChatMessage::load_multiple(&mut txn, chat.id(), 2).await?;
        assert_eq!(loaded, [message_a, message_b.clone()]);

        let loaded = ChatMessage::load_multiple(&mut txn, chat.id(), 1).await?;
        assert_eq!(loaded, [message_b]);

        Ok(())
    }

    #[sqlx::test]
    async fn update_sent_status(pool: SqlitePool) -> anyhow::Result<()> {
        let pool = DbAccess::for_tests(pool);
        let mut connection = pool.write().await?;
        let mut txn = connection.begin().await?;

        let chat = test_chat();
        chat.store(&mut txn).await?;

        let message = test_chat_message(chat.id());
        message.store(&mut txn).await?;

        let loaded = ChatMessage::load(&mut txn, message.id()).await?.unwrap();
        assert!(!loaded.is_sent());

        let sent_at: TimeStamp = Utc::now().into();
        ChatMessage::update_sent_status(&mut txn, loaded.id(), sent_at, true).await?;

        let loaded = ChatMessage::load(&mut txn, message.id()).await?.unwrap();
        assert_eq!(&loaded.timestamp(), sent_at.as_ref());
        assert!(loaded.is_sent());

        Ok(())
    }

    #[sqlx::test]
    async fn last_message(pool: SqlitePool) -> anyhow::Result<()> {
        let pool = DbAccess::for_tests(pool);

        let chat = test_chat();
        chat.store(pool.write().await?).await?;

        let message_a = test_chat_message(chat.id());
        let message_b = test_chat_message(chat.id());

        message_a.store(pool.write().await?).await?;
        message_b.store(pool.write().await?).await?;

        let mut connection = pool.write().await?;
        let mut txn = connection.begin().await?;

        let loaded = ChatMessage::last_message(&mut txn, chat.id()).await?;
        assert_eq!(loaded, Some(message_b));

        Ok(())
    }

    static VERSIONED_MESSAGE: LazyLock<VersionedMessage> = LazyLock::new(|| {
        VersionedMessage::from_mimi_content(&MimiContent::simple_markdown_message(
            "Hello world!".to_string(),
            [0; 16], // simple salt for testing
        ))
        .unwrap()
    });

    #[test]
    fn versioned_message_serde_codec() {
        let bytes = PersistenceCodec::to_vec(&*VERSIONED_MESSAGE).unwrap();
        let diag = cbor_diag::parse_bytes(&bytes[1..]).unwrap().to_hex();
        insta::assert_snapshot!(diag);
    }

    #[test]
    fn versioned_message_deserializes_legacy_unsigned_int_array() {
        #[derive(serde::Serialize)]
        struct LegacyVersionedMessage<'a> {
            version: u16,
            content: &'a Vec<u8>,
        }

        let legacy_message = LegacyVersionedMessage {
            version: VERSIONED_MESSAGE.version,
            content: &VERSIONED_MESSAGE.content,
        };
        let bytes = PersistenceCodec::to_vec(&legacy_message).unwrap();
        let decoded = PersistenceCodec::from_slice::<VersionedMessage>(&bytes).unwrap();

        assert_eq!(decoded.version, VERSIONED_MESSAGE.version);
        assert_eq!(decoded.content, VERSIONED_MESSAGE.content);
    }

    #[test]
    fn versioned_message_deserializes_legacy_system_messages() {
        // Shape of `SystemMessage` before the actor became optional.
        #[derive(serde::Serialize)]
        enum LegacySystemMessage {
            Add(UserId, UserId),
            Remove(UserId, UserId),
        }

        #[derive(serde::Serialize)]
        enum LegacyEventMessage {
            System(LegacySystemMessage),
        }

        let domain: Fqdn = "localhost".parse().unwrap();
        let actor = UserId::random(domain.clone());
        let subject = UserId::random(domain);

        let legacy =
            LegacyEventMessage::System(LegacySystemMessage::Add(actor.clone(), subject.clone()));
        let versioned = VersionedMessage {
            version: CURRENT_MESSAGE_VERSION,
            content: PersistenceCodec::to_vec(&legacy).unwrap(),
        };
        assert_eq!(
            versioned.to_event_message().unwrap(),
            EventMessage::System(SystemMessage::Add(Some(actor.clone()), subject.clone()))
        );

        let legacy =
            LegacyEventMessage::System(LegacySystemMessage::Remove(actor.clone(), subject.clone()));
        let versioned = VersionedMessage {
            version: CURRENT_MESSAGE_VERSION,
            content: PersistenceCodec::to_vec(&legacy).unwrap(),
        };
        assert_eq!(
            versioned.to_event_message().unwrap(),
            EventMessage::System(SystemMessage::Remove(Some(actor), subject))
        );
    }

    #[test]
    fn delete_group_message_serde_codec() {
        let deleter = UserId::new(Uuid::from_u128(1), "localhost".parse().unwrap());
        let event = EventMessage::System(SystemMessage::DeleteGroup(deleter));
        let bytes = PersistenceCodec::to_vec(&event).unwrap();
        let diag = cbor_diag::parse_bytes(&bytes[1..]).unwrap().to_hex();
        insta::assert_snapshot!(diag);
    }

    #[sqlx::test]
    async fn store_load_delete_group_message(pool: SqlitePool) -> anyhow::Result<()> {
        let pool = DbAccess::for_tests(pool);

        let chat = test_chat();
        chat.store(pool.write().await?).await?;

        let deleter = UserId::random("localhost".parse()?);
        let message = ChatMessage::new_system_message(
            chat.id(),
            TimeStamp::now(),
            SystemMessage::DeleteGroup(deleter),
        );
        message.store(pool.write().await?).await?;

        let loaded = ChatMessage::load(pool.read().await?, message.id()).await?;
        assert_eq!(loaded, Some(message));

        Ok(())
    }

    #[sqlx::test]
    async fn backfill_derives_the_event_id_that_store_writes(
        pool: SqlitePool,
    ) -> anyhow::Result<()> {
        let pool = DbAccess::for_tests(pool);
        let chat = test_chat();
        let user = || UserId::random("localhost".parse().unwrap());
        let add = ChatMessage::new_system_message(
            chat.id(),
            TimeStamp::now(),
            SystemMessage::Add(Some(user()), user()),
        );
        let caught_up = ChatMessage::new_system_message(
            chat.id(),
            TimeStamp::now(),
            SystemMessage::Add(None, user()),
        );
        let content = test_chat_message(chat.id());

        pool.with_write_transaction(async |txn| -> anyhow::Result<()> {
            chat.store(&mut *txn).await?;
            for message in [&add, &caught_up, &content] {
                message.store(&mut *txn).await?;
            }
            let stored = ChatMessage::load_event_id(&mut *txn, add.id()).await?;
            assert!(stored.is_some());

            sqlx::query("UPDATE message SET event_id = NULL")
                .execute(txn.as_mut())
                .await?;
            backfill_event_ids(&mut *txn).await?;

            assert_eq!(
                ChatMessage::load_event_id(&mut *txn, add.id()).await?,
                stored
            );
            assert_eq!(
                ChatMessage::load_event_id(&mut *txn, caught_up.id()).await?,
                None
            );
            assert_eq!(
                ChatMessage::load_event_id(&mut *txn, content.id()).await?,
                None
            );
            Ok(())
        })
        .await
    }

    #[sqlx::test]
    async fn backfill_skips_undecodable_messages(pool: SqlitePool) -> anyhow::Result<()> {
        let pool = DbAccess::for_tests(pool);
        let chat = test_chat();
        let user = || UserId::random("localhost".parse().unwrap());
        let add = ChatMessage::new_system_message(
            chat.id(),
            TimeStamp::now(),
            SystemMessage::Add(Some(user()), user()),
        );
        let bad_blob = vec![0xff];
        let bad_message = PersistenceCodec::to_vec(&VersionedMessage {
            version: CURRENT_MESSAGE_VERSION,
            content: vec![0xff],
        })?;

        pool.with_write_transaction(async |txn| -> anyhow::Result<()> {
            chat.store(&mut *txn).await?;
            add.store(&mut *txn).await?;
            let stored = ChatMessage::load_event_id(&mut *txn, add.id()).await?;
            sqlx::query("UPDATE message SET event_id = NULL")
                .execute(txn.as_mut())
                .await?;
            for content in [&bad_blob, &bad_message] {
                sqlx::query(
                    "INSERT INTO message (message_id, chat_id, timestamp, content, sent)
                    VALUES (?, ?, ?, ?, ?)",
                )
                .bind(MessageId::random())
                .bind(chat.id())
                .bind(TimeStamp::now())
                .bind(content)
                .bind(true)
                .execute(txn.as_mut())
                .await?;
            }

            backfill_event_ids(&mut *txn).await?;

            assert_eq!(
                ChatMessage::load_event_id(&mut *txn, add.id()).await?,
                stored
            );
            Ok(())
        })
        .await
    }

    #[test]
    fn versioned_message_serde_json() {
        insta::assert_json_snapshot!(&*VERSIONED_MESSAGE);
    }

    #[sqlx::test]
    async fn delete_message(pool: SqlitePool) -> anyhow::Result<()> {
        let pool = DbAccess::for_tests(pool);
        let mut connection = pool.write().await?;
        let mut txn = connection.begin().await?;

        let chat = test_chat();
        chat.store(&mut txn).await?;

        let message = test_chat_message(chat.id());
        message.store(&mut txn).await?;

        // Verify message exists
        let loaded = ChatMessage::load(&mut txn, message.id()).await?;
        assert!(loaded.is_some());

        // Delete message
        ChatMessage::delete(&mut txn, message.id()).await?;

        // Verify message is gone
        let loaded = ChatMessage::load(&mut txn, message.id()).await?;
        assert!(loaded.is_none());

        Ok(())
    }

    #[sqlx::test]
    async fn delete_message_cascade_edit_history(pool: SqlitePool) -> anyhow::Result<()> {
        use crate::chats::messages::edit::MessageEdit;
        use aircommon::identifiers::MimiId;

        let pool = DbAccess::for_tests(pool);

        let mut connection = pool.write().await?;
        let mut txn = connection.begin().await?;

        let chat = test_chat();
        chat.store(&mut txn).await?;

        let message = test_chat_message(chat.id());
        message.store(&mut txn).await?;

        // Create edit history entry
        let mimi_id = MimiId::from_slice(&[1u8; 32])?;
        let edit_content = MimiContent::simple_markdown_message("Edited!".to_string(), [1; 16]);
        let edit = MessageEdit::new(&mimi_id, message.id(), TimeStamp::now(), &edit_content);
        edit.store(&mut txn).await?;

        // Verify edit history exists
        let found = MessageEdit::find_message_id(&mut txn, &mimi_id).await?;
        assert_eq!(found, Some(message.id()));

        // Delete message - should cascade to edit history
        ChatMessage::delete(&mut txn, message.id()).await?;

        // Verify message is gone
        let loaded = ChatMessage::load(&mut txn, message.id()).await?;
        assert!(loaded.is_none());

        // Verify edit history is also gone (FK cascade)
        let found = MessageEdit::find_message_id(&mut txn, &mimi_id).await?;
        assert!(found.is_none());

        Ok(())
    }

    #[sqlx::test]
    async fn delete_message_cascade_status_records(pool: SqlitePool) -> anyhow::Result<()> {
        use crate::chats::status::StatusRecord;
        use mimi_content::{MessageStatusReport, PerMessageStatus};
        use sqlx::query_scalar;

        let pool = DbAccess::for_tests(pool);

        let mut connection = pool.write().await?;
        let mut txn = connection.begin().await?;

        let chat = test_chat();
        chat.store(&mut txn).await?;

        let message = test_chat_message_with_salt(chat.id(), [0; 16]);
        message.store(&mut txn).await?;

        let mimi_id = message.message().mimi_id().unwrap();

        // Create status record
        let sender = UserId::random("localhost".parse().unwrap());
        let report = MessageStatusReport {
            statuses: vec![PerMessageStatus {
                mimi_id: (*mimi_id).into(),
                status: mimi_content::MessageStatus::Delivered,
            }],
        };
        StatusRecord::borrowed(&sender, report, TimeStamp::now())
            .store_report(&mut txn)
            .await?;
        txn.commit().await?;

        let mut connection = pool.write().await?;
        let mut txn = connection.begin().await?;

        // Verify status record exists
        let count: i64 = query_scalar("SELECT COUNT(*) FROM message_status WHERE message_id = ?")
            .bind(message.id())
            .fetch_one(txn.as_mut())
            .await?;
        assert_eq!(count, 1);

        // Delete message - should cascade to status records
        ChatMessage::delete(&mut txn, message.id()).await?;

        // Verify message is gone
        let loaded = ChatMessage::load(&mut txn, message.id()).await?;
        assert!(loaded.is_none());

        // Verify status records are also gone (FK cascade)
        let count: i64 = query_scalar("SELECT COUNT(*) FROM message_status WHERE message_id = ?")
            .bind(message.id())
            .fetch_one(txn.as_mut())
            .await?;
        assert_eq!(count, 0);

        Ok(())
    }

    #[sqlx::test]
    async fn delete_preserves_other_messages(pool: SqlitePool) -> anyhow::Result<()> {
        let pool = DbAccess::for_tests(pool);
        let mut connection = pool.write().await?;
        let mut txn = connection.begin().await?;

        let chat = test_chat();
        chat.store(&mut txn).await?;

        let message_a = test_chat_message_with_salt(chat.id(), [0; 16]);
        let message_b = test_chat_message_with_salt(chat.id(), [1; 16]);
        let message_c = test_chat_message_with_salt(chat.id(), [2; 16]);

        message_a.store(&mut txn).await?;
        message_b.store(&mut txn).await?;
        message_c.store(&mut txn).await?;

        // Delete only message_b
        ChatMessage::delete(&mut txn, message_b.id()).await?;

        // Verify message_b is gone
        let loaded_b = ChatMessage::load(&mut txn, message_b.id()).await?;
        assert!(loaded_b.is_none());

        // Verify message_a and message_c still exist
        let loaded_a = ChatMessage::load(&mut txn, message_a.id()).await?;
        let loaded_c = ChatMessage::load(&mut txn, message_c.id()).await?;
        assert_eq!(loaded_a, Some(message_a));
        assert_eq!(loaded_c, Some(message_c));

        Ok(())
    }

    #[sqlx::test]
    async fn delete_nonexistent_message(pool: SqlitePool) -> anyhow::Result<()> {
        let pool = DbAccess::for_tests(pool);
        let mut connection = pool.write().await?;
        let mut txn = connection.begin().await?;

        let chat = test_chat();
        chat.store(&mut txn).await?;

        // Try to delete a message that doesn't exist
        let fake_message_id = MessageId::random();
        let result = ChatMessage::delete(&mut txn, fake_message_id).await;

        // Should succeed without error (no-op)
        assert!(result.is_ok());

        Ok(())
    }

    /// Helper to create a message with a specific timestamp (in seconds).
    fn message_at(chat_id: ChatId, secs: i64) -> ChatMessage {
        let sender = &*TEST_SENDER;
        let salt = secs.to_le_bytes();
        let mut salt_16 = [0u8; 16];
        salt_16[..8].copy_from_slice(&salt);
        ChatMessage::new_for_test(
            chat_id,
            MessageId::random(),
            TimeStamp::from(secs * 1_000_000_000),
            ContentMessage::new(
                sender.clone(),
                true,
                MimiContent::simple_markdown_message(format!("msg at {secs}"), salt_16),
                &GroupId::from_slice(&[0]),
            ),
        )
    }

    static TEST_SENDER: LazyLock<UserId> =
        LazyLock::new(|| UserId::random("localhost".parse().unwrap()));

    #[sqlx::test]
    async fn load_before(pool: SqlitePool) -> anyhow::Result<()> {
        let pool = DbAccess::for_tests(pool);
        let mut connection = pool.write().await?;
        let mut txn = connection.begin().await?;

        let chat = test_chat();
        chat.store(&mut txn).await?;

        // Store 5 messages at t=10,20,30,40,50
        let msgs: Vec<_> = [10, 20, 30, 40, 50]
            .into_iter()
            .map(|t| message_at(chat.id(), t))
            .collect();
        for m in &msgs {
            m.store(&mut txn).await?;
        }

        // Load 2 messages before t=35 -> should get t=20, t=30
        let (loaded, has_older) = ChatMessage::load_before(
            &mut txn,
            chat.id(),
            TimeStamp::from(35_000_000_000_i64),
            MessageId::new(Uuid::max()),
            2,
        )
        .await?;
        assert_eq!(loaded.len(), 2);
        assert_eq!(loaded[0].id(), msgs[1].id()); // t=20
        assert_eq!(loaded[1].id(), msgs[2].id()); // t=30
        assert!(has_older); // t=10 exists

        // Load 10 messages before t=35 -> should get t=10, t=20, t=30 with has_older=false
        let (loaded, has_older) = ChatMessage::load_before(
            &mut txn,
            chat.id(),
            TimeStamp::from(35_000_000_000_i64),
            MessageId::new(Uuid::max()),
            10,
        )
        .await?;
        assert_eq!(loaded.len(), 3);
        assert!(!has_older);

        Ok(())
    }

    #[sqlx::test]
    async fn load_after(pool: SqlitePool) -> anyhow::Result<()> {
        let pool = DbAccess::for_tests(pool);
        let mut connection = pool.write().await?;
        let mut txn = connection.begin().await?;

        let chat = test_chat();
        chat.store(&mut txn).await?;

        let msgs: Vec<_> = [10, 20, 30, 40, 50]
            .into_iter()
            .map(|t| message_at(chat.id(), t))
            .collect();
        for m in &msgs {
            m.store(&mut txn).await?;
        }

        // Load 2 messages after t=25 -> should get t=30, t=40
        let (loaded, has_newer) = ChatMessage::load_after(
            &mut txn,
            chat.id(),
            TimeStamp::from(25_000_000_000_i64),
            MessageId::new(Uuid::nil()),
            2,
        )
        .await?;
        assert_eq!(loaded.len(), 2);
        assert_eq!(loaded[0].id(), msgs[2].id()); // t=30
        assert_eq!(loaded[1].id(), msgs[3].id()); // t=40
        assert!(has_newer); // t=50 exists

        // Load 10 messages after t=25 -> should get t=30, t=40, t=50 with has_newer=false
        let (loaded, has_newer) = ChatMessage::load_after(
            &mut txn,
            chat.id(),
            TimeStamp::from(25_000_000_000_i64),
            MessageId::new(Uuid::nil()),
            10,
        )
        .await?;
        assert_eq!(loaded.len(), 3);
        assert!(!has_newer);

        Ok(())
    }

    #[sqlx::test]
    async fn load_around(pool: SqlitePool) -> anyhow::Result<()> {
        let pool = DbAccess::for_tests(pool);
        let mut connection = pool.write().await?;
        let mut txn = connection.begin().await?;

        let chat = test_chat();
        chat.store(&mut txn).await?;

        let msgs: Vec<_> = [10, 20, 30, 40, 50]
            .into_iter()
            .map(|t| message_at(chat.id(), t))
            .collect();
        for m in &msgs {
            m.store(&mut txn).await?;
        }

        // Load around t=30 with half_limit=2
        // Backward (<=30): t=30, t=20 (limit 2), has_older because t=10 exists
        // Forward (>30): t=40, t=50 (limit 2), has_newer=false
        let (loaded, has_older, has_newer) = ChatMessage::load_around(
            &mut txn,
            chat.id(),
            TimeStamp::from(30_000_000_000_i64),
            msgs[2].id(),
            2,
        )
        .await?;
        assert_eq!(loaded.len(), 4); // t=20, t=30, t=40, t=50
        assert_eq!(loaded[0].id(), msgs[1].id()); // t=20
        assert_eq!(loaded[1].id(), msgs[2].id()); // t=30 (anchor)
        assert_eq!(loaded[2].id(), msgs[3].id()); // t=40
        assert_eq!(loaded[3].id(), msgs[4].id()); // t=50
        assert!(has_older); // t=10 exists
        assert!(!has_newer);

        // Load around t=30 with half_limit=10 -> all 5 messages, no more
        let (loaded, has_older, has_newer) = ChatMessage::load_around(
            &mut txn,
            chat.id(),
            TimeStamp::from(30_000_000_000_i64),
            msgs[2].id(),
            10,
        )
        .await?;
        assert_eq!(loaded.len(), 5);
        assert!(!has_older);
        assert!(!has_newer);

        Ok(())
    }

    #[sqlx::test]
    async fn first_unread_message(pool: SqlitePool) -> anyhow::Result<()> {
        let pool = DbAccess::for_tests(pool);
        let mut connection = pool.write().await?;
        let mut txn = connection.begin().await?;

        let chat = test_chat();
        chat.store(&mut txn).await?;

        let msgs: Vec<_> = [10, 20, 30, 40, 50]
            .into_iter()
            .map(|t| message_at(chat.id(), t))
            .collect();
        for m in &msgs {
            m.store(&mut txn).await?;
        }

        let own_user = UserId::random("localhost".parse().unwrap());

        // last_read at t=25 -> first unread is t=30
        let first = ChatMessage::first_unread_message(
            &mut txn,
            chat.id(),
            TimeStamp::from(25_000_000_000_i64),
            &own_user,
        )
        .await?;
        assert_eq!(first.as_ref().map(|m| m.id()), Some(msgs[2].id()));

        // last_read at t=50 -> no unread
        let first = ChatMessage::first_unread_message(
            &mut txn,
            chat.id(),
            TimeStamp::from(50_000_000_000_i64),
            &own_user,
        )
        .await?;
        assert!(first.is_none());

        // Own messages are never unread. All messages were sent by
        // TEST_SENDER, so excluding that sender leaves nothing unread.
        let sender = msgs[2].message().sender().unwrap().clone();
        let first = ChatMessage::first_unread_message(
            &mut txn,
            chat.id(),
            TimeStamp::from(25_000_000_000_i64),
            &sender,
        )
        .await?;
        assert!(first.is_none());

        Ok(())
    }
}
