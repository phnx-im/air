// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

//! A chat with the state derived from it, loaded for many chats at once.

use std::collections::{HashMap, HashSet};

use aircommon::identifiers::{MimiId, UserId};
use chrono::{DateTime, Utc};
use tracing::error;

use crate::{
    Chat, ChatId, ChatMessage, ChatStatus, MessageDraft, UnreadCounts,
    chats::{
        reactions::{LastReaction, Reaction},
        request_expiry::open_request_expires_at,
    },
    clients::CoreUser,
    db::access::ReadTransaction,
    groups::Group,
    user_profiles::{IndexedUserProfile, UserProfile},
};

/// A chat with its unread counts, last activity, draft and group state.
#[derive(Debug, Clone)]
pub struct ChatSummary {
    pub chat: Chat,
    pub unread: UnreadCounts,
    /// Loaded with its mentions, but without its reply, reactions and edit
    /// count.
    pub last_message: Option<ChatMessage>,
    pub last_reaction: Option<LastReaction>,
    pub contact_request_expires_at: Option<DateTime<Utc>>,
    pub draft: Option<MessageDraft>,
    pub is_apq: bool,
    pub pending_commit_failed: bool,
    pub resync_failed: bool,
    pub is_self_chat: bool,
    /// See [`CoreUser::chat_participants`]. Only loaded when requested.
    pub participants: Option<HashSet<UserId>>,
    /// The stored profile of the other user of a connection chat, if any.
    pub connection_profile: Option<UserProfile>,
}

impl CoreUser {
    /// Loads the summaries of the chats with the given ids.
    ///
    /// Keeps the order of `chat_ids` and skips chats that do not exist. The
    /// number of queries does not grow with the number of chats, except for
    /// drafts with a reply and open contact requests, which are rare.
    ///
    /// Decoding the room states for the participants is costly, so they are
    /// only loaded `with_participants`.
    pub async fn chat_summaries(
        &self,
        chat_ids: &[ChatId],
        with_participants: bool,
    ) -> anyhow::Result<Vec<ChatSummary>> {
        let own_user = self.user_id();
        self.db()
            .with_read_transaction(async |txn| -> anyhow::Result<_> {
                Ok(
                    ChatSummary::load_many(&mut *txn, chat_ids, own_user, with_participants)
                        .await?,
                )
            })
            .await
    }
}

impl ChatSummary {
    /// See [`CoreUser::chat_summaries`].
    //
    // Note: The number of queries must not grow with the number of chats,
    // apart from the rare cases above.
    async fn load_many(
        mut txn: impl ReadTransaction,
        chat_ids: &[ChatId],
        own_user: &UserId,
        with_participants: bool,
    ) -> sqlx::Result<Vec<Self>> {
        let chats = Chat::load_many(&mut txn, chat_ids).await?;
        let ids: Vec<ChatId> = chats.iter().map(|chat| chat.id()).collect();

        let mut unread = Chat::unread_counts_many(&mut txn, &ids, own_user)
            .await
            .inspect_err(|error| error!(%error, "Failed to load unread counts"))
            .unwrap_or_default();
        let mut flags = Chat::group_flags_many(&mut txn, &ids)
            .await
            .inspect_err(|error| error!(%error, "Failed to load group flags"))
            .unwrap_or_default();
        let mut last_messages = ChatMessage::last_message_previews(&mut txn, &ids)
            .await
            .inspect_err(|error| error!(%error, "Failed to load last messages"))
            .unwrap_or_default();
        let targets: Vec<(MimiId, bool)> = last_messages
            .values()
            .filter_map(|message| {
                let mimi_id = message.message().mimi_id()?;
                Some((*mimi_id, message.message().sender() == Some(own_user)))
            })
            .collect();
        let mut reactions = Reaction::last_by_targets_for_user(&mut txn, &targets, own_user)
            .await
            .inspect_err(|error| error!(%error, "Failed to load last reactions"))
            .unwrap_or_default();
        let mut drafts = MessageDraft::load_many(&mut txn, &ids)
            .await
            .inspect_err(|error| error!(%error, "Failed to load drafts"))
            .unwrap_or_default();
        let mut room_participants = if with_participants {
            Group::load_participants_many(&mut txn, &ids)
                .await
                .inspect_err(|error| error!(%error, "Failed to load chat participants"))
                .unwrap_or_default()
        } else {
            HashMap::new()
        };
        let mut profiles = IndexedUserProfile::load_for_chats(&mut txn, &ids)
            .await
            .inspect_err(|error| error!(%error, "Failed to load user profiles"))
            .unwrap_or_default();

        let mut chats: HashMap<ChatId, Chat> =
            chats.into_iter().map(|chat| (chat.id(), chat)).collect();
        let mut summaries = Vec::with_capacity(chats.len());
        for chat_id in chat_ids {
            let Some(mut chat) = chats.remove(chat_id) else {
                continue;
            };

            let last_message = last_messages.remove(chat_id);
            chat.last_message_at = last_message.as_ref().map(ChatMessage::timestamp);
            let last_reaction = last_message
                .as_ref()
                .and_then(|message| message.message().mimi_id())
                .and_then(|mimi_id| reactions.remove(mimi_id))
                .map(LastReaction::from);

            let contact_request_expires_at = open_request_expires_at(&mut txn, &chat)
                .await
                .inspect_err(
                    |error| error!(%error, "Failed to load the expiry of a contact request"),
                )
                .ok()
                .flatten();

            let participants = with_participants.then(|| match chat.status() {
                ChatStatus::Inactive(inactive) if !inactive.past_members().is_empty() => {
                    inactive.past_members().iter().cloned().collect()
                }
                _ => room_participants.remove(chat_id).unwrap_or_default(),
            });

            let connection_profile = profiles.remove(chat_id).map(UserProfile::from);

            let flags = flags.remove(chat_id).unwrap_or_default();
            summaries.push(ChatSummary {
                unread: unread.remove(chat_id).unwrap_or_default(),
                last_message,
                last_reaction,
                contact_request_expires_at,
                draft: drafts.remove(chat_id),
                is_apq: flags.is_apq,
                pending_commit_failed: flags.pending_commit_failed,
                resync_failed: flags.resync_failed,
                is_self_chat: flags.is_self_chat,
                participants,
                connection_profile,
                chat,
            });
        }
        Ok(summaries)
    }
}

#[cfg(test)]
mod tests {
    use aircommon::{
        codec::BlobEncoded,
        credentials::RoomPolicyIdentity,
        crypto::indexed_aead::keys::UserProfileKey,
        identifiers::{QsClientId, QsUserId},
        time::TimeStamp,
    };
    use mimi_room_policy::{RoomPolicy, VerifiedRoomState};
    use sqlx::SqlitePool;
    use uuid::Uuid;

    use crate::{
        ChatType, InactiveChat,
        chats::{
            messages::persistence::tests::test_chat_message_from, persistence::tests::test_chat,
        },
        clients::own_client_info::OwnClientInfo,
        db::access::{DbAccess, WriteConnection},
    };

    use super::*;

    fn user() -> UserId {
        UserId::random("localhost".parse().unwrap())
    }

    fn at(secs: i64) -> TimeStamp {
        TimeStamp::from(secs * 1_000_000_000)
    }

    fn unread_chat() -> Chat {
        Chat {
            last_read: DateTime::UNIX_EPOCH,
            ..test_chat()
        }
    }

    /// Stores an APQ group of the chat with `member` in its room state, a
    /// failed commit and a failed resync.
    async fn store_failed_group(
        mut connection: impl WriteConnection,
        chat: &Chat,
        member: &UserId,
    ) -> anyhow::Result<()> {
        let room_state = VerifiedRoomState::new(
            RoomPolicyIdentity::User(member.clone()).to_bytes()?,
            RoomPolicy::default_trusted_private(),
        )?;
        sqlx::query(
            r#"INSERT INTO "group" (
                group_id,
                identity_link_wrapper_key,
                group_state_ear_key,
                room_state,
                pending_commit_failed
            ) VALUES (?, x'00', x'00', ?, TRUE)"#,
        )
        .bind(chat.group_id.as_slice())
        .bind(BlobEncoded(&room_state))
        .execute(connection.as_mut())
        .await?;
        sqlx::query(
            "INSERT INTO pq_group (group_id, t_group_id, self_updated_at) VALUES (x'01', ?, 0)",
        )
        .bind(chat.group_id.as_slice())
        .execute(connection.as_mut())
        .await?;
        sqlx::query(
            "INSERT INTO resync_queue (
                group_id,
                group_state_ear_key,
                identity_link_wrapper_key,
                original_leaf_index,
                status,
                reason
            ) VALUES (?, x'00', x'00', 0, 'failed', 'test')",
        )
        .bind(chat.group_id.as_slice())
        .execute(connection.as_mut())
        .await?;
        Ok(())
    }

    #[sqlx::test]
    async fn each_chat_gets_its_own_state(pool: SqlitePool) -> anyhow::Result<()> {
        let pool = DbAccess::for_tests(pool);
        let mut connection = pool.write().await?;
        let mut txn = connection.begin().await?;

        let own_user = user();
        let bob = user();
        let carol = user();

        // A group with our own message, a reaction, a draft and a failed group
        let group = unread_chat();
        group.store(&mut txn).await?;
        store_failed_group(&mut txn, &group, &own_user).await?;
        let own_message = test_chat_message_from(group.id(), [1; 16], at(10), own_user.clone());
        own_message.store(&mut txn).await?;
        Reaction::new(
            MimiId::from_slice(&[1; 32])?,
            *own_message.message().mimi_id().unwrap(),
            group.id(),
            bob.clone(),
            "emoji".to_owned(),
            at(11),
        )
        .store(&mut txn)
        .await?;
        MessageDraft {
            message: "draft".to_owned(),
            in_reply_to: None,
            editing_id: None,
            updated_at: Utc::now(),
            is_committed: true,
        }
        .store(&mut txn, group.id())
        .await?;

        // A connection with a profile and two unread messages, the last one
        // mentioning us
        let mut contact = unread_chat();
        contact.chat_type = ChatType::Connection(bob.clone());
        contact.store(&mut txn).await?;
        let profile_key = UserProfileKey::random(&bob)?;
        sqlx::query(
            "INSERT INTO user (
                user_uuid,
                user_domain,
                epoch,
                decryption_key_index,
                display_name
            ) VALUES (?, ?, 0, ?, 'Bob')",
        )
        .bind(bob.uuid())
        .bind(bob.domain().clone())
        .bind(profile_key.index().clone())
        .execute(txn.as_mut())
        .await?;
        test_chat_message_from(contact.id(), [2; 16], at(20), bob.clone())
            .store(&mut txn)
            .await?;
        let mut mention = test_chat_message_from(contact.id(), [3; 16], at(21), bob.clone());
        mention.set_mentions_me(true);
        mention.set_mentions(vec![own_user.clone()]);
        mention.store(&mut txn).await?;

        // An inactive chat without messages
        let mut inactive = unread_chat();
        inactive.status = ChatStatus::Inactive(InactiveChat::new(vec![carol.clone()]));
        inactive.store(&mut txn).await?;

        let self_chat = unread_chat();
        self_chat.store(&mut txn).await?;
        OwnClientInfo {
            qs_user_id: QsUserId::random(),
            qs_client_id: QsClientId::random(&mut rand::rng()),
            user_id: own_user.clone(),
            client_id: Uuid::new_v4(),
            self_group_id: Some(self_chat.group_id.clone()),
            self_group_signing_key: None,
        }
        .store(&mut txn)
        .await?;

        let chat_ids = [
            inactive.id(),
            ChatId::random(), // does not exist
            contact.id(),
            group.id(),
            self_chat.id(),
        ];
        let summaries = ChatSummary::load_many(&mut txn, &chat_ids, &own_user, true).await?;
        let [
            inactive_summary,
            contact_summary,
            group_summary,
            self_summary,
        ] = &summaries[..]
        else {
            panic!("unexpected number of summaries: {}", summaries.len());
        };

        assert_eq!(inactive_summary.chat, inactive);
        assert_eq!(inactive_summary.unread, UnreadCounts::default());
        assert!(inactive_summary.last_message.is_none());
        assert_eq!(inactive_summary.participants, Some(HashSet::from([carol])));

        assert_eq!(contact_summary.chat.id(), contact.id());
        assert_eq!(
            contact_summary.unread,
            UnreadCounts {
                messages: 2,
                mentions: 1
            }
        );
        let last_message = contact_summary.last_message.as_ref().unwrap();
        assert_eq!(last_message.id(), mention.id());
        assert_eq!(last_message.mentions(), std::array::from_ref(&own_user));
        assert_eq!(
            contact_summary.chat.last_message_at(),
            Some(mention.timestamp())
        );
        assert!(contact_summary.last_reaction.is_none());
        assert!(contact_summary.draft.is_none());
        assert!(!contact_summary.is_apq);
        assert!(!contact_summary.pending_commit_failed);
        assert!(!contact_summary.resync_failed);
        let profile = contact_summary.connection_profile.as_ref().unwrap();
        assert_eq!(profile.user_id, bob);
        assert_eq!(profile.display_name.as_ref(), "Bob");

        assert_eq!(group_summary.chat.id(), group.id());
        assert_eq!(group_summary.unread, UnreadCounts::default());
        let last_message = group_summary.last_message.as_ref().unwrap();
        assert_eq!(last_message.id(), own_message.id());
        assert!(last_message.mentions().is_empty());
        let last_reaction = group_summary.last_reaction.as_ref().unwrap();
        assert_eq!(last_reaction.reactor, bob);
        assert_eq!(group_summary.draft.as_ref().unwrap().message, "draft");
        assert!(group_summary.is_apq);
        assert!(group_summary.pending_commit_failed);
        assert!(group_summary.resync_failed);
        assert!(!group_summary.is_self_chat);
        assert_eq!(group_summary.participants, Some(HashSet::from([own_user])));
        assert!(group_summary.connection_profile.is_none());

        assert_eq!(self_summary.chat.id(), self_chat.id());
        assert!(self_summary.is_self_chat);

        Ok(())
    }

    #[sqlx::test]
    async fn participants_are_only_loaded_on_request(pool: SqlitePool) -> anyhow::Result<()> {
        let pool = DbAccess::for_tests(pool);
        let mut connection = pool.write().await?;
        let mut txn = connection.begin().await?;

        let chat = test_chat();
        chat.store(&mut txn).await?;

        for with_participants in [false, true] {
            let summaries =
                ChatSummary::load_many(&mut txn, &[chat.id()], &user(), with_participants).await?;
            assert_eq!(summaries.len(), 1);
            assert_eq!(summaries[0].participants.is_some(), with_participants);
        }

        Ok(())
    }
}
