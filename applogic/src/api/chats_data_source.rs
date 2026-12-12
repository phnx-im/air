// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
};

use aircommon::identifiers::{UserId, Username, UsernameHash};
use aircoreclient::{
    AddUsernameContactError, ChatId, MessageId,
    clients::CoreUser,
    db::notification::{DbEntityId, DbNotification},
};
use flutter_rust_bridge::{Rust2DartSendError, frb};
use tokio_stream::StreamExt;
use tokio_util::sync::{CancellationToken, DropGuard};
use tracing::error;

use crate::{
    StreamSink,
    api::{
        chat_details_cubit::chat_details,
        types::{UiChatDetails, UiChatMuted, UiUserId, UiUsername},
        user_cubit::UserCubitBase,
    },
};

/// A delta [`ChatsDataSource`] emits in its stream.
pub struct ChatsDelta {
    pub upserted: Vec<UiChatDetails>,
    pub removed: HashSet<ChatId>,
    /// Only when ordering of chats changed.
    pub order: Option<Vec<ChatId>>,
    pub members: HashMap<ChatId, Vec<UiUserId>>,
}

impl ChatsDelta {
    fn is_empty(&self) -> bool {
        self.upserted.is_empty() && self.removed.is_empty() && self.order.is_none()
    }
}

#[frb(opaque)]
#[derive(Clone)]
pub struct ChatsDataSource {
    inner: Arc<ChatsDataSourceInner>,
}

#[frb(ignore)]
struct ChatsDataSourceInner {
    core_user: CoreUser,
    cancel: CancellationToken,
    _guard: DropGuard,
}

impl ChatsDataSource {
    #[frb(sync)]
    pub fn new(user_cubit: &UserCubitBase) -> Self {
        let cancel = CancellationToken::new();
        let guard = cancel.clone().drop_guard();
        Self {
            inner: Arc::new(ChatsDataSourceInner {
                core_user: user_cubit.core_user().clone(),
                cancel,
                _guard: guard,
            }),
        }
    }

    pub fn close(&self) {
        self.inner.cancel.cancel();
    }

    pub async fn mute(
        &self,
        chat_id: ChatId,
        muted_until: Option<UiChatMuted>,
    ) -> anyhow::Result<()> {
        self.inner
            .core_user
            .set_chat_muted_until(chat_id, muted_until.map(Into::into))
            .await
    }

    pub async fn create_contact_chat(
        &self,
        username: UiUsername,
        hash: UsernameHash,
    ) -> anyhow::Result<Option<AddUsernameContactError>> {
        let username = Username::new(username.plaintext)?;
        let prefer_apq = true;
        self.inner
            .core_user
            .add_contact(username, hash, prefer_apq)
            .await
            .map(Result::err)
    }

    pub async fn create_group_chat(
        &self,
        group_name: String,
        picture: Option<Vec<u8>>,
    ) -> anyhow::Result<ChatId> {
        let is_apq = true;
        self.inner
            .core_user
            .create_chat(group_name, picture, is_apq)
            .await
    }

    /// Long running task
    ///
    /// One delta carrying every chat and the full order, then one delta per database change.
    /// Returns when cancelled.
    pub async fn stream(&self, sink: StreamSink<ChatsDelta>) {
        // Subscribe *before* the initial load not to lose changes.
        let mut notifications = self.inner.core_user.db_notifications();

        let Ok(mut state) = self.inner.initial_load(&sink).await else {
            return;
        };

        loop {
            let next = tokio::select! {
                _ = self.inner.cancel.cancelled() => return,
                notification = notifications.next() => notification,
            };
            let Some(notification) = next else {
                return;
            };

            let affected = state.affected(&notification);
            if affected.is_empty() {
                continue;
            }

            // On failure, the state stays as published and the chats reload
            // with their next change.
            let Ok(delta) = self
                .inner
                .reload(affected, &mut state)
                .await
                .inspect_err(|error| error!(%error, "Failed to reload chats"))
            else {
                continue;
            };
            if !delta.is_empty() && sink.add(delta).is_err() {
                return;
            }
        }
    }
}

impl ChatsDataSourceInner {
    /// Loads the initial state and publishes it to the stream (in chunks).
    ///
    /// Returns the loaded state.
    async fn initial_load(
        &self,
        sink: &StreamSink<ChatsDelta>,
    ) -> Result<LocalState, Rust2DartSendError> {
        let all = self
            .core_user
            .ordered_chat_ids()
            .await
            .inspect_err(|error| error!(%error, "Failed to load chats"))
            .unwrap_or_default();

        if all.is_empty() {
            // Empty account => emit "no chats" delta
            sink.add(ChatsDelta {
                upserted: Vec::new(),
                removed: HashSet::new(),
                order: Some(Vec::new()),
                members: HashMap::default(),
            })?;
            return Ok(LocalState::default());
        }

        let mut state = LocalState {
            // Prefix of `all`: published chats to the stream
            order: Vec::with_capacity(all.len()),
            ..Default::default()
        };

        for chunk in all.chunks(CHUNK) {
            if self.cancel.is_cancelled() {
                return Ok(state);
            }

            let Ok((upserted, members)) = self
                .load_chats(chunk)
                .await
                .inspect_err(|error| error!(%error, "Failed to load chats"))
            else {
                // Published with their next change
                continue;
            };

            state.order.extend(upserted.iter().map(|chat| chat.id));
            for chat in &upserted {
                state.record(chat);
            }

            sink.add(ChatsDelta {
                upserted,
                removed: HashSet::new(),
                order: Some(state.order.clone()),
                members,
            })?;
        }

        Ok(state)
    }

    /// Reloads the affected chats and the order.
    ///
    /// A failed load leaves `state` unchanged. Only a chat that is not loaded
    /// counts as removed.
    async fn reload(
        &self,
        affected: HashSet<ChatId>,
        state: &mut LocalState,
    ) -> anyhow::Result<ChatsDelta> {
        let chat_ids: Vec<ChatId> = affected.into_iter().collect();
        let (mut upserted, mut members) = self.load_chats(&chat_ids).await?;

        let loaded: HashSet<ChatId> = upserted.iter().map(|chat| chat.id).collect();
        let mut removed: HashSet<ChatId> = chat_ids
            .iter()
            .copied()
            .filter(|chat_id| !loaded.contains(chat_id) && state.contains(chat_id))
            .collect();

        // Build the order to publish
        let ordered = self.core_user.ordered_chat_ids().await?;
        let unpublished: Vec<ChatId> = ordered
            .iter()
            .copied()
            .filter(|chat_id| {
                !loaded.contains(chat_id) && (removed.contains(chat_id) || !state.contains(chat_id))
            })
            .collect();
        if !unpublished.is_empty() {
            let (new_chats, new_members) = self.load_chats(&unpublished).await?;
            for chat in &new_chats {
                removed.remove(&chat.id);
            }
            upserted.extend(new_chats);
            members.extend(new_members);
        }

        // Everything is loaded, so update the state
        for chat_id in &removed {
            state.remove(chat_id);
        }
        for chat in &upserted {
            state.record(chat);
        }
        let order: Vec<ChatId> = ordered
            .into_iter()
            .filter(|chat_id| state.contains(chat_id))
            .collect();

        // Chats that dropped out of the order without notification
        let retained: HashSet<ChatId> = order.iter().copied().collect();
        removed.extend(
            state
                .order
                .iter()
                .copied()
                .filter(|chat_id| !retained.contains(chat_id)),
        );
        for chat_id in &removed {
            state.remove(chat_id);
        }

        let reordered = state.order != order;
        if reordered {
            state.order = order.clone();
        }

        Ok(ChatsDelta {
            upserted,
            removed,
            order: reordered.then_some(order),
            members,
        })
    }

    async fn load_chats(
        &self,
        chat_ids: &[ChatId],
    ) -> anyhow::Result<(Vec<UiChatDetails>, HashMap<ChatId, Vec<UiUserId>>)> {
        let summaries = self.core_user.chat_summaries(chat_ids, true).await?;
        let mut chats = Vec::with_capacity(summaries.len());
        let mut members = HashMap::with_capacity(summaries.len());
        for mut summary in summaries {
            let mut chat_members: Vec<UiUserId> = summary
                .participants
                .take()
                .unwrap_or_default()
                .into_iter()
                .map(From::from)
                .collect();
            chat_members.sort_unstable();
            members.insert(summary.chat.id(), chat_members);
            chats.push(chat_details(summary));
        }
        Ok((chats, members))
    }
}

/// Should be around a full screen of chats.
const CHUNK: usize = 32;

/// What has been published to Dart.
///
/// Contains only the data which is enough to answer "which chats does this notification touch" and
/// "have we published this one". The details themselves live on the Dart side.
#[frb(ignore)]
#[derive(Default)]
struct LocalState {
    published: HashMap<ChatId, ChatKeys>,
    // Published order of chats
    order: Vec<ChatId>,
}

#[frb(ignore)]
struct ChatKeys {
    last_message: Option<MessageId>,
    /// Only for connection chats
    peer: Option<UserId>,
}

impl ChatKeys {
    fn of(chat: &UiChatDetails) -> Self {
        Self {
            last_message: chat.last_message.as_ref().map(|m| m.id),
            peer: chat.connection_user_id().cloned().map(UserId::from),
        }
    }
}

impl LocalState {
    fn contains(&self, chat_id: &ChatId) -> bool {
        self.published.contains_key(chat_id)
    }

    fn record(&mut self, chat: &UiChatDetails) {
        self.published.insert(chat.id, ChatKeys::of(chat));
    }

    fn remove(&mut self, chat_id: &ChatId) {
        self.published.remove(chat_id);
    }

    fn affected(&self, notification: &DbNotification) -> HashSet<ChatId> {
        let mut affected = HashSet::new();
        let mut changed_messages = HashSet::new();
        let mut changed_users = HashSet::new();

        for entity_id in notification.ops.keys() {
            match entity_id {
                DbEntityId::User(user_id) => {
                    changed_users.insert(user_id);
                }
                DbEntityId::Chat(chat_id) => {
                    affected.insert(*chat_id);
                }
                DbEntityId::Message(message_id) => {
                    changed_messages.insert(*message_id);
                }
                _ => {}
            }
        }

        if changed_messages.is_empty() && changed_users.is_empty() {
            return affected;
        }

        // Indirectly updated chats
        for (chat_id, keys) in &self.published {
            let indirectly_updated = keys
                .last_message
                .as_ref()
                .is_some_and(|id| changed_messages.contains(id))
                || keys
                    .peer
                    .as_ref()
                    .is_some_and(|id| changed_users.contains(id));
            if indirectly_updated {
                affected.insert(*chat_id);
            }
        }

        affected
    }
}

#[cfg(test)]
mod tests {
    use chrono::Local;

    use crate::api::types::{UiChatStatus, UiChatType, UiUserProfile};

    use super::*;

    fn chat_details(chat_type: UiChatType) -> UiChatDetails {
        UiChatDetails {
            id: ChatId::random(),
            status: UiChatStatus::Active,
            chat_type,
            last_used: Some(Local::now()),
            unread_messages: 0,
            unread_mentions: 0,
            last_message: None,
            last_reaction: None,
            draft: None,
            is_apq: false,
            is_self_chat: false,
            muted_until: None,
            pending_commit_failed: false,
            resync_failed: false,
            contact_request_expires_at: None,
        }
    }

    fn profile_update(user_id: &UserId) -> DbNotification {
        let mut notification = DbNotification::default();
        notification
            .ops
            .insert(DbEntityId::User(user_id.clone()), Default::default());
        notification
    }

    #[test]
    fn a_profile_update_reloads_the_one_to_one_chat_of_its_user() {
        let alice = UserId::random("localhost".parse().unwrap());
        let profile = UiUserProfile::from_user_id(alice.clone());
        let chat_types = [
            UiChatType::Connection(profile.clone()),
            UiChatType::TargetedMessageConnection(profile.clone()),
            UiChatType::PendingConnection(profile),
        ];
        for chat_type in chat_types {
            let chat = chat_details(chat_type);
            let mut state = LocalState::default();
            state.record(&chat);

            let affected = state.affected(&profile_update(&alice));

            assert_eq!(affected, HashSet::from([chat.id]), "{:?}", chat.chat_type);
        }
    }

    #[test]
    fn a_profile_update_of_another_user_reloads_nothing() {
        let alice = UserId::random("localhost".parse().unwrap());
        let bob = UserId::random("localhost".parse().unwrap());
        let profile = UiUserProfile::from_user_id(alice);
        let mut state = LocalState::default();
        state.record(&chat_details(UiChatType::PendingConnection(profile)));

        let affected = state.affected(&profile_update(&bob));

        assert!(affected.is_empty());
    }

    /// Opens the database copy in `AIR_BENCH_DB`, the directory with `air.db`
    /// and the client database.
    async fn bench_data_source() -> ChatsDataSourceInner {
        use aircoreclient::clients::store::ClientRecord;
        use tracing_subscriber::EnvFilter;

        let _ = tracing_subscriber::fmt()
            .with_env_filter(EnvFilter::from_default_env())
            .with_test_writer()
            .try_init();

        let db_path = std::env::var("AIR_BENCH_DB").expect("AIR_BENCH_DB is not set");
        let records = ClientRecord::load_all_from_air_db(&db_path).await.unwrap();
        let record = records
            .iter()
            .max_by_key(|record| (record.is_default, record.created_at))
            .expect("no client record");
        let core_user = CoreUser::load(&db_path, record.client_record_id)
            .await
            .unwrap();
        let cancel = CancellationToken::new();
        ChatsDataSourceInner {
            core_user,
            _guard: cancel.clone().drop_guard(),
            cancel,
        }
    }

    /// Times the initial load against a copy of a real database.
    ///
    /// With `RUST_LOG=sqlx=debug` it also logs every query with its time.
    #[tokio::test(flavor = "multi_thread")]
    #[ignore = "needs a database copy in AIR_BENCH_DB"]
    async fn bench_initial_load() {
        use std::time::Instant;

        let inner = bench_data_source().await;

        let runs: usize = std::env::var("AIR_BENCH_RUNS")
            .map(|runs| runs.parse().unwrap())
            .unwrap_or(30);
        let mut chunk_times = Vec::with_capacity(runs);
        let mut encode_times = Vec::with_capacity(runs);
        for run in 0..runs {
            let start = Instant::now();
            let all = inner.core_user.ordered_chat_ids().await.unwrap();
            let ordered = start.elapsed();
            let chunk = &all[..all.len().min(CHUNK)];
            let (chats, members) = inner.load_chats(chunk).await.unwrap();
            let chunk_time = start.elapsed() - ordered;

            // The first delta, as the stream publishes it
            let num_chats = chats.len();
            let last_messages: Vec<_> = chats.iter().map(|c| c.last_message.clone()).collect();
            let chat_types: Vec<_> = chats.iter().map(|c| c.chat_type.clone()).collect();
            let members_bytes = sse_encoded_len(members.clone());
            let delta = ChatsDelta {
                upserted: chats,
                removed: HashSet::new(),
                order: Some(chunk.to_vec()),
                members,
            };
            let start = Instant::now();
            let bytes = sse_encoded_len(delta);
            let encode_time = start.elapsed();

            if run == 0 {
                let last_message_bytes: usize =
                    last_messages.into_iter().map(sse_encoded_len).sum();
                eprintln!(
                    "cold: {} chats, ordered_chat_ids {ordered:?}, first chunk of {num_chats} \
                     {chunk_time:?}, encode {encode_time:?}",
                    all.len(),
                );
                eprintln!(
                    "size: first delta {bytes} bytes, last_message {last_message_bytes} bytes, \
                     chat_type {} bytes, members {members_bytes} bytes",
                    chat_types.into_iter().map(sse_encoded_len).sum::<usize>(),
                );
            } else {
                chunk_times.push(chunk_time);
                encode_times.push(encode_time);
            }
        }
        let min_median = |times: &mut Vec<std::time::Duration>| {
            times.sort_unstable();
            (times[0], times[times.len() / 2])
        };
        if runs > 1 {
            let (load_min, load_median) = min_median(&mut chunk_times);
            let (encode_min, encode_median) = min_median(&mut encode_times);
            eprintln!(
                "warm: {} runs, first chunk min {load_min:?}, median {load_median:?}, \
                 encode min {encode_min:?}, median {encode_median:?}",
                runs - 1
            );
        }
    }

    /// Size of `value` in the FFI encoding that stream sinks use.
    fn sse_encoded_len(value: impl crate::frb_generated::SseEncode) -> usize {
        let mut serializer = flutter_rust_bridge::for_generated::SseSerializer::new();
        value.sse_encode(&mut serializer);
        serializer.cursor.into_inner().len()
    }

    /// Drops what the preview of the last message does not load.
    fn without_unloaded(mut details: UiChatDetails) -> UiChatDetails {
        if let Some(message) = details.last_message.as_mut() {
            message.in_reply_to_message = None;
            message.reactions = Vec::new();
            if let crate::api::types::UiMessage::Content(content) = &mut message.message {
                content.edits_left = 0;
            }
        }
        details
    }

    /// Compares the batch load with loading every chat on its own, against a
    /// copy of a real database.
    #[tokio::test(flavor = "multi_thread")]
    #[ignore = "needs a database copy in AIR_BENCH_DB"]
    async fn batch_load_matches_per_chat_load() {
        use crate::api::types::{UiChatMessage, UiChatType};

        let inner = bench_data_source().await;
        let core_user = &inner.core_user;
        let chat_ids = core_user.ordered_chat_ids().await.unwrap();
        let (batch, batch_members) = inner.load_chats(&chat_ids).await.unwrap();
        assert_eq!(batch.len(), chat_ids.len());

        for (chat_id, batched) in chat_ids.iter().zip(&batch) {
            let chat = core_user.chat(chat_id).await.unwrap();
            let unread = core_user.unread_counts(*chat_id).await;
            let last_message = core_user.last_message(*chat_id).await.unwrap();
            let last_reaction = match &last_message {
                Some(message) => core_user.last_reaction(message).await.unwrap(),
                None => None,
            };
            let profile = match chat.chat_type() {
                aircoreclient::ChatType::Connection(user_id)
                | aircoreclient::ChatType::TargetedMessageConnection(user_id)
                | aircoreclient::ChatType::PendingConnection(user_id) => {
                    Some(core_user.user_profile(user_id).await)
                }
                _ => None,
            };
            let expected = UiChatDetails {
                id: chat.id,
                status: chat.status.clone().into(),
                chat_type: UiChatType::from_chat_type(chat.chat_type.clone(), profile),
                last_used: last_message
                    .as_ref()
                    .map(|m| m.timestamp())
                    .or(chat.last_message_at())
                    .map(|timestamp| timestamp.with_timezone(&Local)),
                unread_messages: unread.messages,
                unread_mentions: unread.mentions,
                last_message: last_message.map(UiChatMessage::from_message_without_attachments),
                last_reaction: last_reaction.map(Into::into),
                draft: core_user
                    .message_draft(*chat_id)
                    .await
                    .unwrap()
                    .map(Into::into),
                is_apq: core_user.chat_is_apq(*chat_id).await.unwrap(),
                is_self_chat: core_user.chat_is_self_group(&chat.group_id).await.unwrap(),
                muted_until: chat.muted_until.map(Into::into),
                pending_commit_failed: core_user.chat_is_pending(&chat.group_id).await.unwrap(),
                resync_failed: core_user.chat_resync_failed(&chat.group_id).await.unwrap(),
                contact_request_expires_at: core_user
                    .contact_request_expires_at(&chat)
                    .await
                    .unwrap(),
            };
            assert_eq!(
                without_unloaded(batched.clone()),
                without_unloaded(expected),
                "chat {chat_id}"
            );

            let mut members: Vec<UiUserId> = core_user
                .chat_participants(&chat)
                .await
                .unwrap_or_default()
                .into_iter()
                .map(From::from)
                .collect();
            members.sort_unstable();
            assert_eq!(batch_members[chat_id], members, "members of chat {chat_id}");
        }
    }
}
