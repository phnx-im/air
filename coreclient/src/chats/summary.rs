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
    //
    // Note: The number of queries must not grow with the number of chats,
    // apart from the rare cases above.
    pub async fn chat_summaries(
        &self,
        chat_ids: &[ChatId],
        with_participants: bool,
    ) -> anyhow::Result<Vec<ChatSummary>> {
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
                let mut room_participants = if with_participants {
                    Group::load_participants_many(&mut *txn, &ids)
                        .await
                        .inspect_err(|error| error!(%error, "Failed to load chat participants"))
                        .unwrap_or_default()
                } else {
                    HashMap::new()
                };
                let mut profiles = IndexedUserProfile::load_for_chats(&mut *txn, &ids)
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

                    let contact_request_expires_at = open_request_expires_at(&mut *txn, &chat)
                        .await
                        .inspect_err(|error| {
                            error!(%error, "Failed to load the expiry of a contact request")
                        })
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
            })
            .await
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use crate::clients::store::ClientRecord;

    use super::*;

    /// Chunk size of the chat list's first load.
    const CHUNK: usize = 32;

    /// Times each stage of [`CoreUser::chat_summaries`] against the database
    /// copy in `AIR_BENCH_DB`, the directory with `air.db` and the client
    /// database.
    #[tokio::test(flavor = "multi_thread")]
    #[ignore = "needs a database copy in AIR_BENCH_DB"]
    async fn bench_chat_summary_stages() {
        let db_path = std::env::var("AIR_BENCH_DB").expect("AIR_BENCH_DB is not set");
        let records = ClientRecord::load_all_from_air_db(&db_path).await.unwrap();
        let record = records
            .iter()
            .max_by_key(|record| (record.is_default, record.created_at))
            .expect("no client record");
        let core_user = CoreUser::load(&db_path, record.client_record_id)
            .await
            .unwrap();
        let runs: usize = std::env::var("AIR_BENCH_RUNS")
            .map(|runs| runs.parse().unwrap())
            .unwrap_or(100);

        let all = core_user.ordered_chat_ids().await.unwrap();
        let chat_ids = &all[..all.len().min(CHUNK)];
        let own_user = core_user.user_id();

        let mut stages: Vec<(&str, Vec<Duration>)> = Vec::new();
        for _ in 0..runs {
            let start = Instant::now();
            core_user.chat_summaries(chat_ids, true).await.unwrap();
            let total = start.elapsed();

            let times = core_user
                .db()
                .with_read_transaction(async |txn| -> anyhow::Result<_> {
                    let mut times = Vec::new();
                    let mut stage = Instant::now();
                    let mut lap = |name: &'static str| {
                        times.push((name, stage.elapsed()));
                        stage = Instant::now();
                    };

                    let chats = Chat::load_many(&mut *txn, chat_ids).await?;
                    let ids: Vec<ChatId> = chats.iter().map(|chat| chat.id()).collect();
                    lap("Chat::load_many");
                    Chat::unread_counts_many(&mut *txn, &ids, own_user).await?;
                    lap("Chat::unread_counts_many");
                    Chat::group_flags_many(&mut *txn, &ids).await?;
                    lap("Chat::group_flags_many");
                    let last_messages = ChatMessage::last_message_previews(&mut *txn, &ids).await?;
                    lap("ChatMessage::last_message_previews");
                    let targets: Vec<(MimiId, bool)> = last_messages
                        .values()
                        .filter_map(|message| {
                            let mimi_id = message.message().mimi_id()?;
                            Some((*mimi_id, message.message().sender() == Some(own_user)))
                        })
                        .collect();
                    Reaction::last_by_targets_for_user(&mut *txn, &targets, own_user).await?;
                    lap("Reaction::last_by_targets_for_user");
                    MessageDraft::load_many(&mut *txn, &ids).await?;
                    lap("MessageDraft::load_many");
                    Group::load_participants_many(&mut *txn, &ids).await?;
                    lap("Group::load_participants_many");
                    IndexedUserProfile::load_for_chats(&mut *txn, &ids).await?;
                    lap("IndexedUserProfile::load_for_chats");
                    for chat in &chats {
                        open_request_expires_at(&mut *txn, chat).await?;
                    }
                    lap("open_request_expires_at (per chat)");
                    times.push(("chat_summaries (total, own txn)", total));
                    Ok(times)
                })
                .await
                .unwrap();

            if stages.is_empty() {
                stages = times.iter().map(|(name, _)| (*name, Vec::new())).collect();
            }
            for ((_, samples), (_, time)) in stages.iter_mut().zip(times) {
                samples.push(time);
            }
        }

        eprintln!("{} chats, {runs} runs (first run included)", chat_ids.len());
        for (name, mut samples) in stages {
            samples.sort_unstable();
            eprintln!(
                "{name:<38} min {:>10.1?}  median {:>10.1?}",
                samples[0],
                samples[samples.len() / 2]
            );
        }
    }
}
