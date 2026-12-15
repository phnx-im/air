// SPDX-FileCopyrightText: 2023 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

use std::collections::{HashMap, HashSet, hash_map::Entry};
#[cfg(target_os = "linux")]
use std::sync::Arc;
#[cfg(any(target_os = "linux", target_os = "windows"))]
use std::sync::LazyLock;

use aircommon::{identifiers::UserId, messages::client_state::NotificationSuppression};
use aircoreclient::{
    Asset, Chat, ChatId, ChatMessage, ChatNotificationEntry, ChatType, EventMessage, Message,
    SystemMessage, UserProfile,
    clients::{
        CoreUser, SiblingClientStates,
        process::process_qs::{NewChat, ReactionNotification},
    },
};
use serde::{Deserialize, Serialize};
#[cfg(target_os = "linux")]
use tokio::sync::OnceCell;
use tracing::error;
use uuid::Uuid;

use crate::{
    api::{
        markdown::join_preview, notifications::DartNotificationService, types::UiUserId, user::User,
    },
    message_content::MimiContentExt,
};

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "windows")]
mod windows;

/// App id of the running flavor, as exported by the runner.
///
/// Falls back to the production id when the variable is unset, e.g. in tests.
#[cfg(any(target_os = "linux", target_os = "windows"))]
fn app_id() -> &'static str {
    const ENV_VAR: &str = "AIR_APP_ID";
    const FALLBACK: &str = "ms.air.Air";
    static APP_ID: LazyLock<String> =
        LazyLock::new(|| std::env::var(ENV_VAR).unwrap_or_else(|_| FALLBACK.to_owned()));
    &APP_ID
}

/// Alert mode of a chat
enum AlertMode {
    Alert,
    Silent,
}

impl User {
    /// Whether this message never alerts.
    ///
    /// We caused it ourselves, from any of our clients, or it added us, which
    /// the new chat notification covers.
    fn is_quiet(&self, message: &ChatMessage) -> bool {
        let own_user = self.user.user_id();
        message.message().actor() == Some(own_user)
            || matches!(
                message.message(),
                Message::Event(EventMessage::System(SystemMessage::Add(_, added)))
                    if added == own_user
            )
    }

    /// Preview of the content of a message.
    ///
    /// A mention of a chat member shows the local display name, like the
    /// message bubble does. Any other user link shows the sender's hint.
    async fn content_preview(&self, message: &ChatMessage) -> Option<String> {
        let parts = message.message().mimi_content()?.preview()?;
        let mut names = HashMap::new();
        for user_id in message.mentions() {
            let display_name = self.user.user_profile(user_id).await.display_name;
            names.insert(UiUserId::from(user_id.clone()), display_name);
        }
        Some(join_preview(&parts, |user_id, hint| {
            match names.get(user_id) {
                Some(display_name) => format!("@{display_name}"),
                None => hint.to_owned(),
            }
        }))
    }

    /// Text of a message in a notification, with the sender name in front
    /// depending on the chat type.
    async fn message_text(&self, message: &ChatMessage, chat_type: &ChatType) -> Option<String> {
        let content_message = match message.message() {
            Message::Content(content_message) => content_message,
            Message::Event(event_message) => {
                return Some(event_message.string_representation(&self.user).await);
            }
        };
        let content = self.content_preview(message).await?;
        let text = match chat_type {
            ChatType::TargetedMessageConnection(_) | ChatType::Group(_) => {
                let sender = content_message.sender();
                let display_name = self.user.user_profile(sender).await.display_name;
                format!("{display_name}: {content}")
            }
            ChatType::HandleConnection(username) => {
                format!("{username}: {content}", username = username.plaintext())
            }
            ChatType::Connection(_) | ChatType::PendingConnection(_) => content,
        };
        Some(text)
    }

    /// Text of a message in a notification. A message mentioning the local
    /// user gets a distinct text.
    #[cfg(not(target_os = "android"))]
    async fn notification_text(
        &self,
        message: &ChatMessage,
        chat_type: &ChatType,
    ) -> Option<String> {
        if message.mentions_me()
            && let Some(sender) = message.message().sender()
            && let Some(content) = self.content_preview(message).await
        {
            let display_name = self.user.user_profile(sender).await.display_name;
            // TODO: Localization
            return Some(format!("{display_name} mentioned you: {content}"));
        }
        self.message_text(message, chat_type).await
    }

    /// Rebuilds and returns notifications for the chats affected by a batch.
    ///
    /// The batch has new messages, reactions and silent-rebuild triggers.
    ///
    /// - Chats referenced by `messages` from others or by `reactions` alert
    /// - Chats in `changed_chats` (edits, remote deletes, reaction
    ///   retractions), and chats whose only new messages we caused ourselves
    ///   from a sibling client, rebuild silently.
    /// - Alerting wins when a chat appears in both
    /// - Chats suppressed by this or a sibling client never alert.
    ///   Their new entries are marked as notified, which also clears their
    ///   posted notifications.
    /// - Messages already read or notified about don't alert
    /// - Chats with nothing left to notify about are returned as empty
    pub(crate) async fn message_and_reaction_notifications(
        &self,
        messages: &[ChatMessage],
        reactions: &[ReactionNotification],
        changed_chats: &[ChatId],
        local: NotificationSuppression,
        siblings: Option<&SiblingClientStates>,
    ) -> ChatNotificationsBatch {
        // Load all chats at one to avoid multiple lookups in db
        let mut chats: HashMap<ChatId, (Chat, AlertMode)> = HashMap::new();

        // Mentions of the local user break through mute.
        let mentioned_chats: HashSet<ChatId> = messages
            .iter()
            .filter(|message| message.mentions_me())
            .map(|message| message.chat_id())
            .collect();

        // Chats to alert
        for chat_id in messages
            .iter()
            .filter(|message| !self.is_quiet(message))
            .map(|message| message.chat_id())
            .chain(reactions.iter().map(|reaction| reaction.chat_id))
        {
            if local.suppresses(chat_id.uuid())
                || siblings.is_some_and(|siblings| siblings.suppresses(chat_id))
            {
                if let Entry::Vacant(entry) = chats.entry(chat_id)
                    && let Some(chat) = self.user.chat(&chat_id).await
                {
                    if let Err(error) = self.user.mark_chat_notified(chat_id).await {
                        error!(%error, "Failed to mark chat as notified");
                    }
                    entry.insert((chat, AlertMode::Silent));
                }
                continue;
            }
            if let Entry::Vacant(entry) = chats.entry(chat_id)
                && let Some(chat) = self.user.chat(&chat_id).await
                && (!chat.is_muted() || mentioned_chats.contains(&chat_id))
            {
                entry.insert((chat, AlertMode::Alert));
            }
        }

        // Silent chats
        for chat_id in changed_chats.iter().copied().chain(
            messages
                .iter()
                .filter(|message| self.is_quiet(message))
                .map(|message| message.chat_id()),
        ) {
            if let Entry::Vacant(entry) = chats.entry(chat_id)
                && let Some(chat) = self.user.chat(&chat_id).await
            {
                entry.insert((chat, AlertMode::Silent));
            }
        }

        let mut batch = ChatNotificationsBatch::default();

        #[cfg(target_os = "android")]
        for (chat_id, (chat, alert)) in chats {
            match self.rebuild_chat_notification(chat, alert).await {
                ChatNotificationsRebuildOutcome::Notifications(content) => {
                    batch.additions.push(content);
                }
                ChatNotificationsRebuildOutcome::Empty => {
                    batch.empty_chats.push(chat_id);
                }
                ChatNotificationsRebuildOutcome::Skip => {}
            }
        }

        #[cfg(not(target_os = "android"))]
        {
            // One notification per fresh message/reaction, with a random ID so entries accumulate.
            let mut fresh_chats = HashSet::new();
            for message in messages {
                if self.is_quiet(message) {
                    continue;
                }
                let Some((chat, AlertMode::Alert)) = chats.get(&message.chat_id()) else {
                    continue;
                };
                if message.timestamp() <= chat.notification_watermark() {
                    continue;
                }
                fresh_chats.insert(chat.id());
                if (!chat.is_muted() || message.mentions_me())
                    && let Some(body) = self.notification_text(message, chat.chat_type()).await
                {
                    batch.additions.push(NotificationContent {
                        identifier: NotificationId::random(),
                        title: chat_title(&self.user, chat).await,
                        body: truncate_notification_text(body),
                        chat_id: chat.id(),
                        conversation: None,
                    });
                }
            }
            for reaction in reactions {
                let Some((chat, AlertMode::Alert)) = chats.get(&reaction.chat_id) else {
                    continue;
                };
                // Reactions are never marked as read
                if chat
                    .notified_until
                    .is_some_and(|notified_until| reaction.created_at <= notified_until)
                {
                    continue;
                }
                fresh_chats.insert(chat.id());
                if !chat.is_muted() {
                    let reactor = self.user.user_profile(&reaction.reactor).await.display_name;
                    let emoji = &reaction.emoji;
                    // TODO: Localization
                    let target_text = self
                        .message_text(&reaction.original_chat_message, chat.chat_type())
                        .await
                        .unwrap_or_else(|| "your message".to_string());
                    let body = format!("{reactor} reacted {emoji} to {target_text}");
                    batch.additions.push(NotificationContent {
                        identifier: NotificationId::random(),
                        title: chat_title(&self.user, chat).await,
                        body: truncate_notification_text(body),
                        chat_id: chat.id(),
                        conversation: None,
                    });
                }
            }

            // Cancel on empty. A chat with a fresh entry can't be empty.
            for (chat_id, (chat, alert)) in chats {
                if !fresh_chats.contains(&chat_id)
                    && let ChatNotificationsRebuildOutcome::Empty =
                        self.rebuild_chat_notification(chat, alert).await
                {
                    batch.empty_chats.push(chat_id);
                }
            }
        }

        batch
    }

    async fn rebuild_chat_notification(
        &self,
        chat: Chat,
        alert: AlertMode,
    ) -> ChatNotificationsRebuildOutcome {
        let rebuild = match self.user.chat_notification_rebuild_set(chat.id()).await {
            Ok(rebuild) => rebuild,
            Err(error) => {
                error!(%error, "Failed to load chat notification rebuild set");
                return ChatNotificationsRebuildOutcome::Skip;
            }
        };
        let Some(newest) = rebuild.rebuild_set.entries.last() else {
            return ChatNotificationsRebuildOutcome::Empty;
        };

        if let AlertMode::Silent = alert
            && chat.is_muted()
        {
            return ChatNotificationsRebuildOutcome::Skip;
        }

        // Only Android shows the rebuilt conversation
        if cfg!(not(target_os = "android")) {
            return ChatNotificationsRebuildOutcome::Skip;
        }

        let title = chat_title(&self.user, &chat).await;

        // Body of the newest renderable entry: a single unrenderable message must not suppress
        // the notification for the other entries in the set. What we caused ourselves from a
        // sibling client stays in the conversation below, but must never be the alerting text.
        let mut body = None;
        for entry in rebuild.rebuild_set.entries.iter().rev() {
            if let ChatNotificationEntry::Message(message) = entry
                && self.is_quiet(message)
            {
                continue;
            }
            body = self.entry_body(&chat, entry, &rebuild.participants).await;
            if body.is_some() {
                break;
            }
        }
        let Some(body) = body else {
            return ChatNotificationsRebuildOutcome::Skip;
        };

        let mut participants: Vec<ConversationParticipant> = rebuild
            .participants
            .into_iter()
            .map(|(user_id, profile)| conversation_participant(user_id, profile))
            .collect();
        participants.sort_unstable_by_key(|participant| participant.uuid);

        let mut messages = Vec::with_capacity(rebuild.rebuild_set.entries.len());
        for entry in &rebuild.rebuild_set.entries {
            if let Some(message) = self.conversation_message(entry).await {
                messages.push(message);
            }
        }

        let chat_avatar = chat_avatar(&self.user, &chat).await;

        let conversation = ConversationNotification {
            chat_title: title.clone(),
            is_group: chat.chat_type().is_group(),
            own_display_name: rebuild.own_profile.display_name.to_string(),
            participants,
            messages,
            alert: match alert {
                AlertMode::Alert => true,
                AlertMode::Silent => false,
            },
            newest_timestamp: newest.timestamp().to_rfc3339(),
            chat_avatar,
        };

        ChatNotificationsRebuildOutcome::Notifications(NotificationContent {
            identifier: NotificationId::for_chat(chat.id()),
            title,
            body: truncate_notification_text(body),
            chat_id: chat.id(),
            conversation: Some(conversation),
        })
    }

    async fn entry_body(
        &self,
        chat: &Chat,
        entry: &ChatNotificationEntry,
        participants: &HashMap<UserId, UserProfile>,
    ) -> Option<String> {
        match entry {
            ChatNotificationEntry::Message(message) => {
                self.message_text(message, chat.chat_type()).await
            }
            ChatNotificationEntry::Reaction(reaction) => {
                let reactor = match participants.get(&reaction.reactor) {
                    Some(profile) => &profile.display_name,
                    None => &UserProfile::from_user_id(&reaction.reactor).display_name,
                };
                let target_text = match &reaction.target {
                    Some(message) => self.message_text(message, chat.chat_type()).await,
                    None => None,
                };
                let target_text = target_text.unwrap_or_else(|| "your message".to_owned());
                // TODO: Localization
                Some(format!(
                    "{reactor} reacted {} to {target_text}",
                    reaction.emoji
                ))
            }
        }
    }

    /// Renders a rebuild-set entry as a single line of the conversation payload.
    async fn conversation_message(
        &self,
        entry: &ChatNotificationEntry,
    ) -> Option<ConversationMessage> {
        match entry {
            ChatNotificationEntry::Message(message) => {
                let text = match message.message() {
                    Message::Content(_) => self.content_preview(message).await?,
                    // event message: has no sender, the text is self-contained
                    Message::Event(event_message) => {
                        event_message.string_representation(&self.user).await
                    }
                };
                Some(ConversationMessage {
                    sender_uuid: message.message().sender().map(|sender| sender.uuid()),
                    text: truncate_notification_text(text),
                    is_reaction: false,
                    timestamp: message.timestamp().timestamp_millis(),
                })
            }
            ChatNotificationEntry::Reaction(reaction) => {
                let target_text = match &reaction.target {
                    Some(message) => self.content_preview(message).await,
                    None => None,
                };
                let target_text = target_text.unwrap_or_else(|| "your message".to_owned());
                Some(ConversationMessage {
                    sender_uuid: Some(reaction.reactor.uuid()),
                    // TODO: Localization
                    text: truncate_notification_text(format!(
                        "Reacted {} to {target_text}",
                        reaction.emoji
                    )),
                    is_reaction: true,
                    timestamp: reaction.created_at.timestamp_millis(),
                })
            }
        }
    }

    /// Send notifications for new chats.
    pub(crate) async fn new_chat_notifications(
        &self,
        new_chats: &[NewChat],
        notifications: &mut Vec<NotificationContent>,
    ) {
        for NewChat { chat_id, added_by } in new_chats {
            // A chat one of our own clients added us in (e.g. self-group).
            if added_by == self.user.user_id() {
                continue;
            }
            if let Some(chat) = self.user.chat(chat_id).await {
                if chat.is_muted() {
                    continue;
                }
                let title = format!(
                    "You were added to {}",
                    chat.attributes().map(|a| a.title()).unwrap_or("a group"),
                );
                let body = "Say hi to everyone".to_owned();
                notifications.push(NotificationContent {
                    identifier: NotificationId::random(),
                    title: title.to_owned(),
                    body: body.to_owned(),
                    chat_id: *chat_id,
                    conversation: None,
                });
            }
        }
    }

    /// Send notifications for new connection requests.
    pub(crate) async fn new_connection_request_notifications(
        &self,
        connection_chats: &[ChatId],
        notifications: &mut Vec<NotificationContent>,
    ) {
        for chat_id in connection_chats {
            if let Some(chat) = self.user.chat(chat_id).await {
                let (title, body) = match chat.chat_type() {
                    ChatType::Connection(user_id) => {
                        let contact_name = self.user.user_profile(user_id).await.display_name;
                        (
                            format!("New connection with {contact_name}"),
                            "Say hi".to_owned(),
                        )
                    }
                    ChatType::PendingConnection(user_id) => {
                        let contact_name = self.user.user_profile(user_id).await.display_name;
                        (
                            format!("New contact request from {contact_name}"),
                            "Tap to respond".to_owned(),
                        )
                    }
                    _ => continue,
                };
                notifications.push(NotificationContent {
                    identifier: NotificationId::random(),
                    title,
                    body,
                    chat_id: *chat_id,
                    conversation: None,
                });
            }
        }
    }
}

#[derive(Debug, Serialize, Deserialize)]
pub struct NotificationId(pub Uuid);

impl NotificationId {
    pub(crate) fn random() -> Self {
        Self(Uuid::new_v4())
    }

    pub(crate) fn update_required_id() -> Self {
        Self(uuid::uuid!("42d3fcea-3383-42d3-abd4-f3427e945311"))
    }

    /// Stable ID for a chat notification
    pub(crate) fn for_chat(chat_id: ChatId) -> Self {
        Self(chat_id.uuid())
    }
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NotificationContent {
    pub identifier: NotificationId,
    pub title: String,
    pub body: String,
    pub chat_id: ChatId,
    /// Structured conversation payload for Android `MessagingStyle` notifications.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub conversation: Option<ConversationNotification>,
}

/// Structured payload a chat rebuilt conversation notification.
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationNotification {
    pub chat_title: String,
    pub is_group: bool,
    /// Device owner
    pub own_display_name: String,
    /// Senders/reactors referenced by `messages`, deduplicated
    pub participants: Vec<ConversationParticipant>,
    /// Chronological, as most CHAT_NOTIFICATION_REBUILD_LIMIT entries
    pub messages: Vec<ConversationMessage>,
    /// `false` for silent rebuilds (delete/edit/retraction)
    pub alert: bool,
    /// Timestamp of the newest rebuild-set entry covered by this notification (RFC 3339)
    pub newest_timestamp: String,
    /// The chat's avatar: the group picture for a group chat, the
    /// counterpart's profile picture for a 1:1 chat
    ///
    /// Base64 on JNI JSON path
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        with = "base64_avatar"
    )]
    pub chat_avatar: Option<Vec<u8>>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationParticipant {
    /// Stable `Person` key
    pub uuid: Uuid,
    pub display_name: String,
    /// Small image bytes (webp/jpeg)
    ///
    /// Base64 on JNI JSON path
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        with = "base64_avatar"
    )]
    pub avatar: Option<Vec<u8>>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationMessage {
    /// References a participant uuid (reactor for reactions) if it is not a system message,
    /// otherwise absent.
    pub sender_uuid: Option<Uuid>,
    pub text: String,
    /// Rendering hint: italize the line for reactions
    pub is_reaction: bool,
    /// Milliseconds since epoch
    pub timestamp: i64,
}

#[derive(Debug)]
pub struct NotificationHandle {
    pub identifier: NotificationId,
    pub chat_id: Option<ChatId>,
}

/// The chat's own avatar: the group picture for a group chat, the
/// counterpart's profile picture for a 1:1 chat.
async fn chat_avatar(user: &CoreUser, chat: &Chat) -> Option<Vec<u8>> {
    match chat.chat_type() {
        ChatType::Group(attrs) => attrs.picture().map(|bytes| bytes.to_vec()),
        // No profile to load before the other party is known.
        ChatType::HandleConnection(_) => None,
        ChatType::Connection(user_id)
        | ChatType::PendingConnection(user_id)
        | ChatType::TargetedMessageConnection(user_id) => user
            .user_profile(user_id)
            .await
            .profile_picture
            .map(|asset| match asset {
                Asset::Value(bytes) => bytes,
            }),
    }
}

async fn chat_title(user: &CoreUser, chat: &Chat) -> String {
    match chat.chat_type() {
        ChatType::Group(attrs) => attrs.title().to_owned(),
        ChatType::HandleConnection(username) => username.plaintext().to_owned(),
        ChatType::Connection(user_id)
        | ChatType::PendingConnection(user_id)
        | ChatType::TargetedMessageConnection(user_id) => {
            user.user_profile(user_id).await.display_name.to_string()
        }
    }
}

fn conversation_participant(user_id: UserId, profile: UserProfile) -> ConversationParticipant {
    let avatar = profile.profile_picture.map(|asset| match asset {
        Asset::Value(bytes) => bytes,
    });
    ConversationParticipant {
        // TODO: should we include domain here?
        uuid: user_id.uuid(),
        display_name: profile.display_name.to_string(),
        avatar,
    }
}

mod base64_avatar {
    use base64::{Engine, prelude::BASE64_STANDARD};
    use serde::{Deserialize, Deserializer, Serializer};

    pub(super) fn serialize<S>(avatar: &Option<Vec<u8>>, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        match avatar {
            Some(bytes) => serializer.serialize_str(&BASE64_STANDARD.encode(bytes)),
            None => serializer.serialize_none(),
        }
    }

    pub(super) fn deserialize<'de, D>(deserializer: D) -> Result<Option<Vec<u8>>, D::Error>
    where
        D: Deserializer<'de>,
    {
        let encoded: Option<String> = Option::deserialize(deserializer)?;
        encoded
            .map(|value| {
                BASE64_STANDARD
                    .decode(value)
                    .map_err(serde::de::Error::custom)
            })
            .transpose()
    }
}

/// Cap on `NotificationContent::body` and every `ConversationMessage::text`
///
/// This makes sure that JNI JSON and the FRB payloads are bounded (up to 25 messages plus avatars
/// per rebuild).
const NOTIFICATION_TEXT_LIMIT: usize = 400;

fn truncate_notification_text(mut text: String) -> String {
    let Some(truncate_at) = text
        .char_indices()
        .nth(NOTIFICATION_TEXT_LIMIT)
        .map(|(idx, _)| idx)
    else {
        return text;
    };
    text.replace_range(truncate_at..text.len(), "...");
    text
}

#[derive(Debug, Clone)]
pub(crate) struct NotificationService {
    #[cfg(any(target_os = "ios", target_os = "android", target_os = "macos"))]
    dart_service: DartNotificationService,
    #[cfg(target_os = "linux")]
    // Linux notifications are lazily initialized to keep service init synchronous.
    linux: Arc<OnceCell<Option<linux::LinuxNotifier>>>,
}

impl NotificationService {
    #[allow(unused_variables)]
    pub(crate) fn new(dart_service: DartNotificationService) -> Self {
        Self {
            #[cfg(any(target_os = "ios", target_os = "android", target_os = "macos"))]
            dart_service,
            #[cfg(target_os = "linux")]
            linux: Default::default(),
        }
    }

    pub(crate) async fn show_notification(&self, notification: NotificationContent) {
        #[cfg(any(target_os = "ios", target_os = "android", target_os = "macos"))]
        self.dart_service.send_notification(notification).await;
        #[cfg(target_os = "windows")]
        match tokio::task::spawn_blocking(move || windows::show(notification)).await {
            Ok(Ok(())) => {}
            Ok(Err(error)) => error!(%error, "Failed to send desktop notification"),
            Err(error) => error!(%error, "Failed to send desktop notification"),
        }
        #[cfg(target_os = "linux")]
        if let Some(notifier) = self.linux.get_or_init(linux::LinuxNotifier::new).await
            && let Err(error) = notifier.show(notification).await
        {
            error!(%error, "Failed to send desktop notification");
        }
    }

    /// Cancels all notifications belonging to the given chats.
    ///
    /// Resolves chats to concrete notification identifiers via the active notification handles, so
    /// it works regardless of how identifiers are assigned per platform.
    pub(crate) async fn cancel_chat_notifications(
        &self,
        chat_ids: impl IntoIterator<Item = ChatId>,
    ) {
        let chat_ids: HashSet<ChatId> = chat_ids.into_iter().collect();
        if chat_ids.is_empty() {
            return;
        }
        let identifiers: Vec<NotificationId> = self
            .get_active_notifications()
            .await
            .into_iter()
            .filter_map(|handle| {
                chat_ids
                    .contains(&handle.chat_id?)
                    .then_some(handle.identifier)
            })
            .collect();
        if identifiers.is_empty() {
            return;
        }
        self.cancel_notifications(identifiers).await;
    }

    pub(crate) async fn get_active_notifications(&self) -> Vec<NotificationHandle> {
        #[cfg(any(target_os = "ios", target_os = "android", target_os = "macos"))]
        {
            self.dart_service.get_active_notifications().await
        }
        #[cfg(target_os = "linux")]
        {
            Vec::new()
        }
        #[cfg(target_os = "windows")]
        {
            match tokio::task::spawn_blocking(windows::active).await {
                Ok(Ok(handles)) => handles,
                Ok(Err(error)) => {
                    error!(%error, "Failed to list active notifications");
                    Vec::new()
                }
                Err(error) => {
                    error!(%error, "Failed to list active notifications");
                    Vec::new()
                }
            }
        }
    }

    #[allow(unused_variables)]
    pub(crate) async fn cancel_notifications(&self, identifiers: Vec<NotificationId>) {
        #[cfg(any(target_os = "ios", target_os = "android", target_os = "macos"))]
        self.dart_service.cancel_notifications(identifiers).await;
        #[cfg(target_os = "windows")]
        match tokio::task::spawn_blocking(move || windows::cancel(&identifiers)).await {
            Ok(Ok(())) => {}
            Ok(Err(error)) => error!(%error, "Failed to cancel notifications"),
            Err(error) => error!(%error, "Failed to cancel notifications"),
        }
    }
}

/// A batch of notifications for a batch of chats.
#[derive(Debug, Default)]
pub(crate) struct ChatNotificationsBatch {
    /// Notifications to show
    pub(crate) additions: Vec<NotificationContent>,
    /// Candidates for cancellation
    pub(crate) empty_chats: Vec<ChatId>,
}

/// Outcome of rebuilding a single chat's notification
#[derive(Debug)]
#[expect(clippy::large_enum_variant)]
enum ChatNotificationsRebuildOutcome {
    /// Chat has content to notify about
    /// => replace existing notification
    ///
    /// The payload is only consumed on Android; on other platforms the rebuild is used solely
    /// to detect empty chats.
    #[cfg_attr(not(target_os = "android"), expect(dead_code))]
    Notifications(NotificationContent),
    /// Chat build set is empty
    /// => cancel any existing notification
    Empty,
    /// The chat is muted, missing or its content failed to render
    /// => leave existing notification untouched
    Skip,
}

// Android rebuilds one notification per chat instead of one per message.
#[cfg(all(test, not(target_os = "android")))]
mod tests {
    use aircoreclient::ChatMuted;
    use airserver_test_harness::utils::{core_user_ext::CoreUserExt, setup::TestBackend};

    use super::*;

    const NON_MEMBER_URI: &str = "mimi://localhost/u/00000000-0000-0000-0000-000000000003";

    struct Received {
        bodies: Vec<String>,
        alice: String,
        bob: String,
    }

    /// Bob in a group with Alice receives a plain message, a mention of
    /// himself and a reaction to his own message from Alice.
    ///
    /// The mention names Bob by a hint that is not his display name, and also
    /// links a user who is not in the group.
    async fn receive_message_mention_and_reaction(muted_until: Option<ChatMuted>) -> Received {
        let mut setup = TestBackend::single().await;
        let [alice, bob] = Box::pin(setup.add_users()).await;
        let chat_id = setup.connected_group(&alice, &[&bob]).await;
        bob.set_chat_muted_until(chat_id, muted_until)
            .await
            .unwrap();

        bob.send_text(chat_id, "from bob").await;
        let processed = alice.drain().await;
        let bob_message = processed.new_messages.last().unwrap().id();

        alice.send_text(chat_id, "hello").await;
        let mention = format!(
            "Hi [@Bob]({}) and [@Carol]({NON_MEMBER_URI})!",
            bob.user_id().uri()
        );
        alice.send_text(chat_id, &mention).await;
        alice
            .send_reaction(chat_id, bob_message, "👍".to_owned())
            .await
            .unwrap();
        alice.outbound_service().run_once().await;

        let processed = bob.drain().await;
        let alice_name = bob.user_profile(alice.user_id()).await.display_name;
        let bob_name = bob.user_profile(bob.user_id()).await.display_name;
        let outgoing = crate::outgoing_store::OutgoingStore::new(
            std::env::temp_dir(),
            bob.clone(),
            crate::outgoing_store::ProcessKind::App,
        );
        let batch = User::from_core_user(bob, outgoing)
            .message_and_reaction_notifications(
                &processed.new_messages,
                &processed.reaction_notifications,
                &processed.chats_with_changed_notifications,
                NotificationSuppression::None,
                None,
            )
            .await;
        Received {
            bodies: batch
                .additions
                .into_iter()
                .map(|notification| notification.body)
                .collect(),
            alice: alice_name.to_string(),
            bob: bob_name.to_string(),
        }
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn mention_gets_distinct_text() {
        let Received { bodies, alice, bob } = receive_message_mention_and_reaction(None).await;
        assert_eq!(
            bodies,
            [
                format!("{alice}: hello"),
                format!("{alice} mentioned you: Hi @{bob} and @Carol!"),
                format!("{alice} reacted 👍 to {bob}: from bob"),
            ]
        );
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn muted_chat_alerts_only_for_mention() {
        let Received { bodies, alice, bob } =
            receive_message_mention_and_reaction(Some(ChatMuted::Forever)).await;
        assert_eq!(
            bodies,
            [format!("{alice} mentioned you: Hi @{bob} and @Carol!")]
        );
    }
}
