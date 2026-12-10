// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

//! A chat with the state derived from it, loaded for many chats at once.

use std::collections::{HashMap, HashSet};

use aircommon::identifiers::{MimiId, UserId};
use chrono::{DateTime, Utc};
use tracing::error;

use crate::{
    Chat, ChatId, ChatMessage, ChatStatus, ChatType, MessageDraft, UnreadCounts,
    chats::{
        reactions::{LastReaction, Reaction},
        request_expiry::open_request_expires_at,
    },
    clients::CoreUser,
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
    /// See [`CoreUser::chat_participants`].
    pub participants: HashSet<UserId>,
    /// The profile of the other user of a connection chat.
    pub connection_profile: Option<UserProfile>,
}

impl CoreUser {
    /// Loads the summaries of the chats with the given ids.
    ///
    /// Keeps the order of `chat_ids` and skips chats that do not exist. The
    /// number of queries does not grow with the number of chats, except for
    /// drafts with a reply and open contact requests, which are rare.
    //
    // Note: The implementation must have a constant number of queries to
    // load this data independently of number of given `chat_ids`.
    pub async fn chat_summaries(&self, chat_ids: &[ChatId]) -> anyhow::Result<Vec<ChatSummary>> {
        let own_user = self.user_id();
        self.db()
            .with_read_transaction(async |txn| -> anyhow::Result<_> {
                let chats = Chat::load_many(&mut *txn, chat_ids).await?;
                let ids: Vec<ChatId> = chats.iter().map(|chat| chat.id()).collect();

                let mut unread = Chat::unread_counts_many(&mut *txn, &ids, own_user)
                    .await
                    .inspect_err(|error| error!(%error, "Failed to load unread counts"))
                    .unwrap_or_default();
                let mut flags = Chat::group_flags_many(&mut *txn, &ids)
                    .await
                    .inspect_err(|error| error!(%error, "Failed to load group flags"))
                    .unwrap_or_default();
                let mut last_messages = ChatMessage::last_message_previews(&mut *txn, &ids)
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
                let mut reactions =
                    Reaction::last_by_targets_for_user(&mut *txn, &targets, own_user)
                        .await
                        .inspect_err(|error| error!(%error, "Failed to load last reactions"))
                        .unwrap_or_default();
                let mut drafts = MessageDraft::load_many(&mut *txn, &ids)
                    .await
                    .inspect_err(|error| error!(%error, "Failed to load drafts"))
                    .unwrap_or_default();
                let mut room_participants = Group::load_participants_many(&mut *txn, &ids)
                    .await
                    .inspect_err(|error| error!(%error, "Failed to load chat participants"))
                    .unwrap_or_default();
                let mut profiles = IndexedUserProfile::load_for_chats(&mut *txn, &ids)
                    .await
                    .inspect_err(|error| error!(%error, "Failed to load user profiles"))
                    .unwrap_or_default();

                let mut chats: HashMap<ChatId, Chat> =
                    chats.into_iter().map(|chat| (chat.id(), chat)).collect();
                let mut summaries = Vec::with_capacity(chats.len());
                for chat_id in chat_ids {
                    let Some(chat) = chats.remove(chat_id) else {
                        continue;
                    };

                    let last_message = last_messages.remove(chat_id);
                    let last_reaction = last_message
                        .as_ref()
                        .and_then(|message| message.message().mimi_id())
                        .and_then(|mimi_id| reactions.remove(mimi_id))
                        .map(LastReaction::from);

                    let contact_request_expires_at = open_request_expires_at(&mut *txn, &chat)
                        .await
                        .inspect_err(|error| {
                            error!(%error, "Failed to load the expiry of a contact request")
                        })
                        .ok()
                        .flatten();

                    let participants = match chat.status() {
                        ChatStatus::Inactive(inactive) if !inactive.past_members().is_empty() => {
                            inactive.past_members().iter().cloned().collect()
                        }
                        _ => room_participants.remove(chat_id).unwrap_or_default(),
                    };

                    let connection_profile = match chat.chat_type() {
                        ChatType::Connection(user_id)
                        | ChatType::TargetedMessageConnection(user_id)
                        | ChatType::PendingConnection(user_id) => Some(
                            profiles
                                .remove(chat_id)
                                .map(UserProfile::from)
                                .unwrap_or_else(|| UserProfile::from_user_id(user_id)),
                        ),
                        ChatType::HandleConnection(_) | ChatType::Group(_) => None,
                    };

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
            })
            .await
    }
}
