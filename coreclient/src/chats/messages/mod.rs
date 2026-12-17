// SPDX-FileCopyrightText: 2023 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

use aircommon::{OpenMlsCrypto, RustCrypto, identifiers::MimiId, time::TimeStamp};
use anyhow::Context;
use indexmap::IndexMap;
use mimi_content::{
    MessageStatus, MimiContent,
    content_container::{Disposition, NestedPart},
};
use tracing::{error, warn};

use crate::{
    clients::{CoreUser, attachment::MessageAttachments},
    db::access::ReadTransaction,
    groups::Group,
};

use super::*;

use edit::{EDIT_WINDOW, MAX_EDITS};

pub(crate) mod content;
pub(crate) mod edit;
mod event_id;
pub(crate) mod mentions;
pub(crate) mod persistence;

#[derive(PartialEq, Debug, Clone)]
pub(crate) struct TimestampedMessage {
    timestamp: TimeStamp,
    message: Message,
    mentions_me: bool,
    /// Mentions of chat members, captured when the message was received,
    /// sent or edited
    mentions: Vec<UserId>,
}

impl TimestampedMessage {
    /// Returns the timestamp of the message. If the message was sent, it's the
    /// timestamp issues by the DS, otherwise it's the timestamp when the
    /// message was created.
    pub(crate) fn timestamp(&self) -> TimeStamp {
        self.timestamp
    }

    /// Mark the message as sent and update the timestamp. If the message was
    /// already marked as sent, nothing happens.
    pub(super) fn mark_as_sent(&mut self, ds_timestamp: TimeStamp) {
        if let Message::Content(content) = &mut self.message {
            self.timestamp = ds_timestamp;
            content.sent = true
        }
    }

    /// Creates a new timestamped message from a MimiContent.
    ///
    /// If content is an error, a chat message containing an error event is created
    /// instead.
    pub(crate) fn from_mimi_content_result(
        content: mimi_content::Result<MimiContent>,
        timestamp: TimeStamp,
        sender: &UserId,
        group: &Group,
    ) -> Self {
        let (message, mentions) = match content {
            Ok(content) => {
                let mentions = mentions::valid_mentions(&content, group.members());
                let message = Message::Content(Box::new(ContentMessage::new(
                    sender.clone(),
                    true,
                    content,
                    group.group_id(),
                )));
                (message, mentions)
            }
            Err(error) => {
                warn!(%error, "Invalid message content");
                let message = Message::Event(EventMessage::Error(ErrorMessage::new(
                    "Invalid message content".to_owned(),
                )));
                (message, Vec::new())
            }
        };
        let own_user_id = group.own_user_id();
        let mentions_me = sender != own_user_id && mentions.contains(own_user_id);
        Self {
            timestamp,
            message,
            mentions_me,
            mentions,
        }
    }

    pub(crate) fn system_message(system_message: SystemMessage, ds_timestamp: TimeStamp) -> Self {
        let message = Message::Event(EventMessage::System(system_message));
        Self {
            message,
            timestamp: ds_timestamp,
            mentions_me: false,
            mentions: Vec::new(),
        }
    }
}

/// Identifier of a message in a chat
#[derive(Debug, derive_more::Display, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[display("{uuid}")]
pub struct MessageId {
    pub uuid: Uuid,
}

impl MessageId {
    pub(crate) fn random() -> Self {
        Self {
            uuid: Uuid::new_v4(),
        }
    }

    pub fn new(uuid: Uuid) -> Self {
        Self { uuid }
    }

    pub fn uuid(&self) -> Uuid {
        self.uuid
    }
}

#[derive(PartialEq, Debug, Clone)]
pub struct ChatMessage {
    pub(super) chat_id: ChatId,
    pub(super) message_id: MessageId,
    pub(super) in_reply_to: Option<(MimiId, Option<InReplyToMessage>)>,
    pub(super) timestamped_message: TimestampedMessage,
    pub(super) status: MessageStatus,
    pub(super) event_mimi_id: Option<MimiId>,
    pub(super) reactions: IndexMap<String, Vec<UserId>>,
    pub(super) edit_count: u32,
}

impl ChatMessage {
    /// Create a new chat message from a group message. New messages are marked as unread by
    /// default.
    pub(crate) fn new(
        chat_id: ChatId,
        message_id: MessageId,
        timestamped_message: TimestampedMessage,
    ) -> Self {
        Self {
            chat_id,
            message_id,
            in_reply_to: None,
            timestamped_message,
            status: MessageStatus::Unread,
            event_mimi_id: None,
            reactions: IndexMap::new(),
            edit_count: 0,
        }
    }

    pub(crate) fn new_system_message(
        chat_id: ChatId,
        ds_timestamp: TimeStamp,
        system_message: SystemMessage,
    ) -> Self {
        Self::new(
            chat_id,
            MessageId::random(),
            TimestampedMessage::system_message(system_message, ds_timestamp),
        )
    }

    /// Returns true if the message is a deletable system message or another
    /// kind of message.
    pub(crate) async fn is_deletable(&self, txn: impl ReadTransaction) -> anyhow::Result<bool> {
        let Message::Event(EventMessage::System(system_message)) = self.message() else {
            return Ok(true);
        };
        let chat = Chat::load(txn, &self.chat_id)
            .await?
            .with_context(|| format!("Can't find chat with id {}", self.chat_id))?;
        Ok(system_message.is_deletable(chat.is_open_request()))
    }

    pub fn new_for_test(
        chat_id: ChatId,
        message_id: MessageId,
        timestamp: TimeStamp,
        message: impl Into<Message>,
    ) -> Self {
        Self {
            chat_id,
            message_id,
            timestamped_message: TimestampedMessage {
                timestamp,
                message: message.into(),
                mentions_me: false,
                mentions: Vec::new(),
            },
            in_reply_to: None,
            status: MessageStatus::Unread,
            event_mimi_id: None,
            reactions: IndexMap::new(),
            edit_count: 0,
        }
    }

    pub(crate) fn new_unsent_message(
        sender: UserId,
        chat_id: ChatId,
        message_id: MessageId,
        content: MimiContent,
        group_id: &GroupId,
    ) -> Self {
        let message = Message::Content(Box::new(ContentMessage::new(
            sender, false, content, group_id,
        )));
        let timestamped_message = TimestampedMessage {
            message,
            timestamp: TimeStamp::now(),
            mentions_me: false,
            mentions: Vec::new(),
        };
        Self {
            chat_id,
            message_id,
            in_reply_to: None,
            timestamped_message,
            status: MessageStatus::Unread,
            event_mimi_id: None,
            reactions: IndexMap::new(),
            edit_count: 0,
        }
    }

    /// An unsent message whose content is not final yet.
    ///
    /// No Mimi ID is calculated, because it depends on the content and the
    /// final content is not known yet.
    pub(crate) fn new_provisional_message(
        sender: UserId,
        chat_id: ChatId,
        message_id: MessageId,
        content: MimiContent,
    ) -> Self {
        let message = Message::Content(Box::new(ContentMessage {
            mimi_id: None,
            sender,
            sent: false,
            content,
            edited_at: None,
        }));
        let timestamped_message = TimestampedMessage {
            message,
            timestamp: TimeStamp::now(),
            mentions_me: false,
            mentions: Vec::new(),
        };
        Self {
            chat_id,
            message_id,
            in_reply_to: None,
            timestamped_message,
            status: MessageStatus::Unread,
            event_mimi_id: None,
            reactions: IndexMap::new(),
            edit_count: 0,
        }
    }

    /// Create a `MimiContent` with `NullPart` and `replaces` set to the MIMI ID of
    /// the given message. This is used for message deletions, where the content is
    /// replaced with a NullPart to indicate that the message has been deleted,
    /// while still keeping the message visible as a "deleted" placeholder.
    pub(crate) fn null_part_content(&self) -> anyhow::Result<MimiContent> {
        let salt: [u8; 16] = RustCrypto::default().random_array()?;
        Ok(MimiContent {
            salt: salt.to_vec(),
            replaces: self.message().mimi_id().map(|id| (*id).into()),
            topic_id: Default::default(),
            expires: None,
            in_reply_to: None,
            extensions: Default::default(),
            nested_part: NestedPart::NullPart {
                disposition: Disposition::Render,
                language: String::new(),
            },
        })
    }

    /// Mark the message as sent and update the timestamp.
    pub(crate) async fn mark_as_sent(
        &mut self,
        connection: impl WriteConnection,
        ds_timestamp: TimeStamp,
    ) -> sqlx::Result<()> {
        Self::update_sent_status(connection, self.id(), ds_timestamp, true).await?;
        self.timestamped_message.mark_as_sent(ds_timestamp);
        Ok(())
    }

    pub(crate) async fn mark_as_edited(
        &mut self,
        connection: impl WriteConnection,
        edited_at: TimeStamp,
    ) -> sqlx::Result<()> {
        Self::update_edited_at(connection, self.id(), edited_at).await?;
        self.set_edited_at(edited_at);
        Ok(())
    }

    pub fn id_ref(&self) -> &MessageId {
        &self.message_id
    }

    pub fn id(&self) -> MessageId {
        self.message_id
    }

    pub fn timestamp(&self) -> DateTime<Utc> {
        *self.timestamped_message.timestamp()
    }

    /// Whether the message body mentions the local user
    pub fn mentions_me(&self) -> bool {
        self.timestamped_message.mentions_me
    }

    pub(crate) fn set_mentions_me(&mut self, mentions_me: bool) {
        self.timestamped_message.mentions_me = mentions_me;
    }

    /// Mentions of chat members, captured when the message was received,
    /// sent or edited
    pub fn mentions(&self) -> &[UserId] {
        &self.timestamped_message.mentions
    }

    pub(crate) fn set_mentions(&mut self, mentions: Vec<UserId>) {
        self.timestamped_message.mentions = mentions;
    }

    #[cfg(test)]
    pub(crate) fn set_timestamp(&mut self, at: TimeStamp) {
        self.timestamped_message.timestamp = at;
    }

    pub fn edited_at(&self) -> Option<TimeStamp> {
        if let Message::Content(content_message) = &self.timestamped_message.message {
            content_message.edited_at
        } else {
            None
        }
    }

    pub fn set_edited_at(&mut self, edit_created_at: TimeStamp) {
        if let Message::Content(content_message) = &mut self.timestamped_message.message {
            content_message.edited_at = Some(edit_created_at)
        }
    }

    pub fn is_sent(&self) -> bool {
        if let Message::Content(content) = &self.timestamped_message.message {
            content.was_sent()
        } else {
            true
        }
    }

    pub fn status(&self) -> MessageStatus {
        self.status
    }

    pub(crate) fn set_status(&mut self, status: MessageStatus) {
        self.status = status;
    }

    pub fn chat_id(&self) -> ChatId {
        self.chat_id
    }

    pub fn message(&self) -> &Message {
        &self.timestamped_message.message
    }

    pub fn into_message(self) -> Message {
        self.timestamped_message.message
    }

    pub fn set_content_message(&mut self, message: ContentMessage) {
        self.timestamped_message.message = Message::Content(Box::new(message));
    }

    pub fn message_mut(&mut self) -> &mut Message {
        &mut self.timestamped_message.message
    }

    pub fn in_reply_to(&self) -> Option<&(MimiId, Option<InReplyToMessage>)> {
        self.in_reply_to.as_ref()
    }

    pub fn take_in_reply_to(&mut self) -> Option<(MimiId, Option<InReplyToMessage>)> {
        self.in_reply_to.take()
    }

    pub fn reactions(&self) -> &IndexMap<String, Vec<UserId>> {
        &self.reactions
    }

    /// Until when the sender can edit this message. Returns `None` once they
    /// cannot edit it anymore, because it is not sent yet, deleted, or was
    /// edited [`MAX_EDITS`] times.
    pub fn editable_until(&self) -> Option<DateTime<Utc>> {
        let Message::Content(content) = self.message() else {
            return None;
        };
        let editable =
            content.was_sent() && !self.message().is_deleted() && self.edit_count < MAX_EDITS;
        editable.then(|| self.timestamp() + EDIT_WINDOW)
    }

    /// How many more times the sender can edit this message.
    pub fn edits_left(&self) -> u32 {
        MAX_EDITS.saturating_sub(self.edit_count)
    }
}

#[derive(PartialEq, Debug, Clone)]
pub struct InReplyToMessage {
    pub message_id: MessageId,
    pub sender: UserId,
    pub mimi_content: Option<MimiContent>,
    /// Attachment records of the replied-to message.
    pub attachments: MessageAttachments,
    /// Mentions of chat members in the replied-to message.
    pub mentions: Vec<UserId>,
}

// WARNING: If this type is changed, a new `VersionedMessage` variant must be
// introduced and the storage logic changed accordingly.
#[derive(PartialEq, Debug, Clone, Serialize, Deserialize)]
pub enum Message {
    Content(Box<ContentMessage>),
    Event(EventMessage),
}

impl From<ContentMessage> for Message {
    fn from(content_message: ContentMessage) -> Self {
        Self::Content(Box::new(content_message))
    }
}

impl From<EventMessage> for Message {
    fn from(event_message: EventMessage) -> Self {
        Self::Event(event_message)
    }
}

impl Message {
    pub fn with_content(content: ContentMessage) -> Self {
        Self::Content(Box::new(content))
    }

    pub fn mimi_id(&self) -> Option<&MimiId> {
        match self {
            Message::Content(content_message) => content_message.mimi_id(),
            Message::Event(_) => None,
        }
    }

    pub fn sender(&self) -> Option<&UserId> {
        match self {
            Message::Content(content_message) => Some(content_message.sender()),
            Message::Event(_) => None,
        }
    }

    /// The user whose action produced this message.
    /// Unlike [`Self::sender`], this also resolves event messages.
    pub fn actor(&self) -> Option<&UserId> {
        match self {
            Message::Content(content_message) => Some(content_message.sender()),
            Message::Event(event_message) => event_message.actor(),
        }
    }

    pub fn mimi_content(&self) -> Option<&MimiContent> {
        match self {
            Message::Content(content_message) => Some(content_message.content()),
            Message::Event(_) => None,
        }
    }

    pub(crate) fn mimi_content_mut(&mut self) -> Option<&mut MimiContent> {
        match self {
            Message::Content(content_message) => Some(content_message.as_mut().content_mut()),
            Message::Event(_) => None,
        }
    }

    pub fn is_deleted(&self) -> bool {
        self.mimi_content().is_some_and(|c| {
            matches!(
                c.nested_part,
                NestedPart::NullPart {
                    disposition: Disposition::Render,
                    ..
                }
            )
        })
    }

    /// Whether this message took the place of an earlier one, that is, whether
    /// it is an edit or a deletion.
    pub fn is_replacement(&self) -> bool {
        self.mimi_content()
            .is_some_and(|content| content.replaces.is_some())
    }
}

// WARNING: If this type is changed, a new `VersionedMessage` variant must be
// introduced and the storage logic changed accordingly.
#[derive(PartialEq, Debug, Clone, Serialize, Deserialize)]
pub struct ContentMessage {
    pub(super) mimi_id: Option<MimiId>,
    pub(super) sender: UserId,
    pub(super) sent: bool,
    pub(super) content: MimiContent,
    pub(super) edited_at: Option<TimeStamp>,
}

impl ContentMessage {
    pub fn new(sender: UserId, sent: bool, content: MimiContent, group_id: &GroupId) -> Self {
        // Calculating Mimi ID should never fail, however, since it is calculated partially from
        // the input from the user, we don't want to rely on panicking. Instead, the message does
        // not have a valid Mimi ID.
        let mimi_id = MimiId::calculate(group_id, &sender, &content)
            .inspect_err(|error| error!(%error, "Failed to calculate Mimi ID"))
            .ok();
        Self {
            mimi_id,
            sender,
            sent,
            content,
            edited_at: None,
        }
    }

    pub fn into_sender_and_content(self) -> (UserId, MimiContent) {
        (self.sender, self.content)
    }

    pub fn sender(&self) -> &UserId {
        &self.sender
    }

    /// Mimi ID of the message
    ///
    /// Might be missing if it could not be calculated. Or it was not calculated for this message.
    pub fn mimi_id(&self) -> Option<&MimiId> {
        self.mimi_id.as_ref()
    }

    pub fn was_sent(&self) -> bool {
        self.sent
    }

    pub fn content(&self) -> &MimiContent {
        &self.content
    }

    pub fn content_mut(&mut self) -> &mut MimiContent {
        &mut self.content
    }

    pub fn edited_at(&self) -> Option<TimeStamp> {
        self.edited_at
    }
}

// WARNING: If this type is changed, a new `VersionedMessage` variant must be
// introduced and the storage logic changed accordingly.
#[derive(PartialEq, Debug, Clone, Serialize, Deserialize)]
pub enum EventMessage {
    System(SystemMessage),
    Error(ErrorMessage),
}

// WARNING: If this type is changed, a new `VersionedMessage` variant must be
// introduced and the storage logic changed accordingly.
#[derive(PartialEq, Debug, Clone, Serialize, Deserialize)]
pub enum SystemMessage {
    // The first user is the adder/remover, the second the added/removed. The
    // actor is unknown for changes discovered by a resync.
    Add(Option<UserId>, UserId),
    Remove(Option<UserId>, UserId),
    ChangeTitle {
        user_id: UserId,
        old_title: String,
        new_title: String,
    },
    ChangePicture(UserId),
    /// We received a connection request from another user. The String is the
    /// name of the chat through which the request was made. Only in messages
    /// stored before [`Self::ReceivedGroupConnectionRequest`].
    ReceivedDirectConnectionRequest {
        sender: UserId,
        chat_name: String,
    },
    ReceivedHandleConnectionRequest {
        sender: UserId,
        user_handle: Username,
    },
    /// We accepted a connection request from another user. The Username is
    /// the username through which the connection was made.
    AcceptedConnectionRequest {
        contact: UserId,
        user_handle: Option<Username>,
    },
    /// We received a confirmation for a connection request we sent to another user. The optional
    /// Username is the username through which the connection was made, if any.
    ReceivedConnectionConfirmation {
        sender: UserId,
        user_handle: Option<Username>,
    },
    /// We requested a connection with another user through a username.
    NewHandleConnectionChat(Username),
    /// We requested a connection with another user through a group chat
    /// that was not recorded. See [`Self::SentGroupConnectionRequest`].
    NewDirectConnectionChat(UserId),
    CreateGroup(UserId),
    DeleteGroup(UserId),
    /// We got onboarded into a group after linking.
    Onboarded,
    /// A device, identified by its client id, was linked.
    DeviceLinked(Uuid),
    /// A device, identified by its client id, was unlinked.
    DeviceUnlinked(Uuid),
    /// We received another connection request through one of our usernames
    /// while an earlier one of the same sender is pending.
    ReceivedAdditionalUsernameConnectionRequest {
        sender: UserId,
        username: Username,
    },
    /// We received another connection request through a group chat while an
    /// earlier one of the same sender is pending. The String is the name of
    /// the group chat. Only in messages stored before
    /// [`Self::ReceivedAdditionalGroupConnectionRequest`].
    ReceivedAdditionalDirectConnectionRequest {
        sender: UserId,
        chat_name: String,
    },
    /// When the self-chat is created for the first time.
    SelfChatCreated,
    /// We received a connection request from another user through a group
    /// chat. The title is looked up when the message is shown, so the group
    /// chat may be gone or not on this device yet.
    ReceivedGroupConnectionRequest {
        sender: UserId,
        origin_chat_id: ChatId,
    },
    /// We received another connection request through a group chat while an
    /// earlier one of the same sender is pending. See
    /// [`Self::ReceivedGroupConnectionRequest`].
    ReceivedAdditionalGroupConnectionRequest {
        sender: UserId,
        origin_chat_id: ChatId,
    },
    /// We requested a connection with another user through a group chat. See
    /// [`Self::ReceivedGroupConnectionRequest`].
    SentGroupConnectionRequest {
        recipient: UserId,
        origin_chat_id: ChatId,
    },
    /// A connection request we received can no longer be accepted, because
    /// its sender retracted it.
    ConnectionRequestUnavailable,
    /// The connection requests we received from a sender expired before we
    /// answered them.
    ConnectionRequestExpired,
    /// A connection request we sent expired before the recipient answered it.
    SentConnectionRequestExpired,
    /// A connection request we sent was closed, since it went to someone who
    /// is a contact already.
    SentConnectionRequestAlreadyConnected {
        contact: UserId,
    },
    /// We marked the contact as verified, on this device or another one.
    ContactVerified {
        contact: UserId,
    },
    /// We removed the verification mark of the contact, on this device or
    /// another one.
    ContactUnverified {
        contact: UserId,
    },
}

impl EventMessage {
    /// See [`SystemMessage::actor`].
    pub fn actor(&self) -> Option<&UserId> {
        match self {
            EventMessage::System(system_message) => system_message.actor(),
            EventMessage::Error(_) => None,
        }
    }

    /// Returns a string representation of the event for use in UI
    /// notifications.
    pub async fn string_representation(&self, core_user: &CoreUser) -> String {
        match self {
            EventMessage::System(system) => system.string_representation(core_user).await,
            EventMessage::Error(error) => error.message().to_string(),
        }
    }
}

impl SystemMessage {
    /// The message announcing a request we received through one of our
    /// usernames. An `additional` request joins the pending ones of its
    /// sender.
    pub(crate) fn received_username_connection_request(
        sender: UserId,
        username: Username,
        additional: bool,
    ) -> Self {
        if additional {
            SystemMessage::ReceivedAdditionalUsernameConnectionRequest { sender, username }
        } else {
            SystemMessage::ReceivedHandleConnectionRequest {
                sender,
                user_handle: username,
            }
        }
    }

    /// The message announcing a request we received through a group chat. An
    /// `additional` request joins the pending ones of its sender.
    pub(crate) fn received_group_connection_request(
        sender: UserId,
        origin_chat_id: ChatId,
        additional: bool,
    ) -> Self {
        if additional {
            SystemMessage::ReceivedAdditionalGroupConnectionRequest {
                sender,
                origin_chat_id,
            }
        } else {
            SystemMessage::ReceivedGroupConnectionRequest {
                sender,
                origin_chat_id,
            }
        }
    }

    /// The user who performed the group operation this message reports.
    pub fn actor(&self) -> Option<&UserId> {
        match self {
            SystemMessage::Add(actor, _) | SystemMessage::Remove(actor, _) => actor.as_ref(),
            SystemMessage::ChangeTitle { user_id, .. }
            | SystemMessage::ChangePicture(user_id)
            | SystemMessage::CreateGroup(user_id)
            | SystemMessage::DeleteGroup(user_id) => Some(user_id),
            SystemMessage::ReceivedDirectConnectionRequest { .. }
            | SystemMessage::ReceivedHandleConnectionRequest { .. }
            | SystemMessage::AcceptedConnectionRequest { .. }
            | SystemMessage::ReceivedConnectionConfirmation { .. }
            | SystemMessage::NewHandleConnectionChat(_)
            | SystemMessage::NewDirectConnectionChat(_)
            | SystemMessage::Onboarded
            | SystemMessage::DeviceLinked(_)
            | SystemMessage::DeviceUnlinked(_)
            | SystemMessage::ReceivedAdditionalUsernameConnectionRequest { .. }
            | SystemMessage::ReceivedAdditionalDirectConnectionRequest { .. }
            | SystemMessage::SelfChatCreated
            | SystemMessage::ReceivedGroupConnectionRequest { .. }
            | SystemMessage::ReceivedAdditionalGroupConnectionRequest { .. }
            | SystemMessage::SentGroupConnectionRequest { .. }
            | SystemMessage::ConnectionRequestUnavailable
            | SystemMessage::ConnectionRequestExpired
            | SystemMessage::SentConnectionRequestExpired
            | SystemMessage::SentConnectionRequestAlreadyConnected { .. }
            | SystemMessage::ContactVerified { .. }
            | SystemMessage::ContactUnverified { .. } => None,
        }
    }

    /// Specifies whether a system message is deletable.
    pub fn is_deletable(&self, open_request: bool) -> bool {
        match self {
            SystemMessage::Add(actor, _) | SystemMessage::Remove(actor, _) => actor.is_some(),
            SystemMessage::DeviceLinked(_)
            | SystemMessage::DeviceUnlinked(_)
            | SystemMessage::SelfChatCreated => false,
            SystemMessage::ReceivedDirectConnectionRequest { .. }
            | SystemMessage::ReceivedHandleConnectionRequest { .. }
            | SystemMessage::ReceivedGroupConnectionRequest { .. }
            | SystemMessage::ReceivedAdditionalUsernameConnectionRequest { .. }
            | SystemMessage::ReceivedAdditionalDirectConnectionRequest { .. }
            | SystemMessage::ReceivedAdditionalGroupConnectionRequest { .. }
            | SystemMessage::NewHandleConnectionChat(_)
            | SystemMessage::NewDirectConnectionChat(_)
            | SystemMessage::SentGroupConnectionRequest { .. } => !open_request,
            SystemMessage::ChangeTitle { .. }
            | SystemMessage::ChangePicture(_)
            | SystemMessage::AcceptedConnectionRequest { .. }
            | SystemMessage::ReceivedConnectionConfirmation { .. }
            | SystemMessage::CreateGroup(_)
            | SystemMessage::DeleteGroup(_)
            | SystemMessage::Onboarded
            | SystemMessage::ConnectionRequestUnavailable
            | SystemMessage::ConnectionRequestExpired
            | SystemMessage::SentConnectionRequestExpired
            | SystemMessage::SentConnectionRequestAlreadyConnected { .. }
            | SystemMessage::ContactVerified { .. }
            | SystemMessage::ContactUnverified { .. } => true,
        }
    }

    async fn string_representation(&self, core_user: &CoreUser) -> String {
        match self {
            SystemMessage::Add(Some(adder), added) => {
                let adder_display_name = core_user.user_profile(adder).await.display_name;
                let added_display_name = core_user.user_profile(added).await.display_name;
                format!("{adder_display_name} added {added_display_name} to the chat")
            }
            SystemMessage::Add(None, added) => {
                let added_display_name = core_user.user_profile(added).await.display_name;
                format!("{added_display_name} was added to the chat")
            }
            SystemMessage::Remove(Some(remover), removed) => {
                let remover_display_name = core_user.user_profile(remover).await.display_name;
                let removed_display_name = core_user.user_profile(removed).await.display_name;
                format!("{remover_display_name} removed {removed_display_name} from the chat")
            }
            SystemMessage::Remove(None, removed) => {
                let removed_display_name = core_user.user_profile(removed).await.display_name;
                format!("{removed_display_name} was removed from the chat")
            }
            SystemMessage::ChangeTitle {
                user_id,
                old_title,
                new_title,
            } => {
                let user_display_name = core_user.user_profile(user_id).await.display_name;
                format!(
                    "{user_display_name} changed the group name from \"{old_title}\" to \"{new_title}\""
                )
            }
            SystemMessage::ChangePicture(user_id) => {
                let user_display_name = core_user.user_profile(user_id).await.display_name;
                format!("{user_display_name} changed the group picture")
            }
            SystemMessage::NewHandleConnectionChat(user_handle) => {
                let username_str = user_handle.plaintext();
                format!("You requested a connection with {username_str}")
            }
            SystemMessage::ReceivedConnectionConfirmation {
                sender: user_id,
                user_handle,
            }
            | SystemMessage::AcceptedConnectionRequest {
                contact: user_id,
                user_handle,
            } => {
                let user_display_name = core_user.user_profile(user_id).await.display_name;
                let base_str = format!("You connected with {user_display_name}");
                if let Some(username) = user_handle {
                    let username_str = username.plaintext();
                    format!("{base_str} through username {username_str}")
                } else {
                    base_str
                }
            }
            SystemMessage::ReceivedHandleConnectionRequest {
                sender: user_id,
                user_handle,
            } => {
                let display_name = core_user.user_profile(user_id).await.display_name;
                let username = user_handle.plaintext();
                format!(
                    "{display_name} sent you a contact request through your username {username}."
                )
            }
            SystemMessage::ReceivedDirectConnectionRequest {
                sender: user_id,
                chat_name,
            } => {
                let display_name = core_user.user_profile(user_id).await.display_name;
                format!(
                    "{display_name} sent you a contact request through the group chat {chat_name}."
                )
            }
            SystemMessage::NewDirectConnectionChat(user_id) => {
                let display_name = core_user.user_profile(user_id).await.display_name;
                format!("You requested a connection with {display_name}")
            }
            SystemMessage::ReceivedAdditionalUsernameConnectionRequest { sender, username } => {
                let display_name = core_user.user_profile(sender).await.display_name;
                let username = username.plaintext();
                format!(
                    "{display_name} also sent you a contact request through your \
                    username {username}."
                )
            }
            SystemMessage::ReceivedAdditionalDirectConnectionRequest { sender, chat_name } => {
                let display_name = core_user.user_profile(sender).await.display_name;
                format!(
                    "{display_name} also sent you a contact request through the group \
                    chat {chat_name}."
                )
            }
            SystemMessage::ReceivedGroupConnectionRequest {
                sender,
                origin_chat_id,
            } => {
                let display_name = core_user.user_profile(sender).await.display_name;
                let origin = group_chat_reference(core_user, origin_chat_id).await;
                format!("{display_name} sent you a contact request through {origin}.")
            }
            SystemMessage::ReceivedAdditionalGroupConnectionRequest {
                sender,
                origin_chat_id,
            } => {
                let display_name = core_user.user_profile(sender).await.display_name;
                let origin = group_chat_reference(core_user, origin_chat_id).await;
                format!("{display_name} also sent you a contact request through {origin}.")
            }
            SystemMessage::SentGroupConnectionRequest {
                recipient,
                origin_chat_id,
            } => {
                let display_name = core_user.user_profile(recipient).await.display_name;
                let origin = group_chat_reference(core_user, origin_chat_id).await;
                format!("You requested a connection with {display_name} through {origin}")
            }
            SystemMessage::ConnectionRequestUnavailable => {
                "The contact request is no longer available.".into()
            }
            SystemMessage::ConnectionRequestExpired => "Contact request expired.".into(),
            SystemMessage::SentConnectionRequestExpired => "Your contact request expired. If you \
                still want to add this person as a contact, send them a new request."
                .into(),
            SystemMessage::SentConnectionRequestAlreadyConnected { contact } => {
                let display_name = core_user.user_profile(contact).await.display_name;
                format!("{display_name} is already your contact. This request was closed.")
            }
            SystemMessage::ContactVerified { contact } => {
                let display_name = core_user.user_profile(contact).await.display_name;
                format!("You marked {display_name} as verified.")
            }
            SystemMessage::ContactUnverified { contact } => {
                let display_name = core_user.user_profile(contact).await.display_name;
                format!("You marked {display_name} as unverified.")
            }
            SystemMessage::CreateGroup(user_id) => {
                let user_display_name = core_user.user_profile(user_id).await.display_name;
                format!("{user_display_name} created the group")
            }
            SystemMessage::DeleteGroup(deleter) => {
                let deleter_display_name = core_user.user_profile(deleter).await.display_name;
                format!("{deleter_display_name} deleted the chat")
            }
            SystemMessage::Onboarded => {
                "This client has been onboarded into the group after linking".into()
            }
            SystemMessage::DeviceLinked(client_id) => {
                let devices = core_user.linked_devices().await.unwrap_or_default();
                match devices.iter().find(|device| &device.client_id == client_id) {
                    Some(device) => format!("{} was linked", device.name),
                    None => "A new device was linked".into(),
                }
            }
            SystemMessage::DeviceUnlinked(client_id) => {
                let devices = core_user.linked_devices().await.unwrap_or_default();
                match devices.iter().find(|device| &device.client_id == client_id) {
                    Some(device) => format!("{} was unlinked", device.name),
                    None => "A device was unlinked".into(),
                }
            }
            SystemMessage::SelfChatCreated => "Use this chat as your personal notepad. Messages \
                are synced across all of your account's linked devices."
                .into(),
        }
    }
}

/// "the group chat <title>", or a generic reference if the group chat is not
/// on this device.
async fn group_chat_reference(core_user: &CoreUser, chat_id: &ChatId) -> String {
    let chat = core_user.chat(chat_id).await;
    match chat.as_ref().and_then(Chat::attributes) {
        Some(attributes) => format!("the group chat {}", attributes.title()),
        None => "a mutual group chat".to_owned(),
    }
}

// WARNING: If this type is changed, the storage and loading logic in the
// `crate::chat::messages::persistence` module must be updated
// accordingly and the `MESSAGE_CONTENT_FORMAT_VERSION` constant must be
// incremented by one.
#[derive(PartialEq, Debug, Clone, Serialize, Deserialize)]
pub struct ErrorMessage {
    message: String,
}

impl ErrorMessage {
    pub fn new(message: String) -> Self {
        Self { message }
    }

    pub fn message(&self) -> &str {
        self.message.as_ref()
    }
}

impl From<ErrorMessage> for String {
    fn from(ErrorMessage { message }: ErrorMessage) -> String {
        message
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn user() -> UserId {
        UserId::random("localhost".parse().unwrap())
    }

    #[test]
    fn device_self_chat_and_actorless_messages_are_never_deletable() {
        for message in [
            SystemMessage::DeviceLinked(Uuid::new_v4()),
            SystemMessage::DeviceUnlinked(Uuid::new_v4()),
            SystemMessage::SelfChatCreated,
            SystemMessage::Add(None, user()),
            SystemMessage::Remove(None, user()),
        ] {
            for open_request in [false, true] {
                assert!(!message.is_deletable(open_request), "{message:?}");
            }
        }
    }

    #[test]
    fn request_messages_are_deletable_once_the_request_is_closed() {
        let username = Username::new("alice".to_owned()).unwrap();
        for message in [
            SystemMessage::received_username_connection_request(user(), username.clone(), false),
            SystemMessage::received_username_connection_request(user(), username.clone(), true),
            SystemMessage::received_group_connection_request(user(), ChatId::random(), false),
            SystemMessage::received_group_connection_request(user(), ChatId::random(), true),
            SystemMessage::NewHandleConnectionChat(username),
            SystemMessage::SentGroupConnectionRequest {
                recipient: user(),
                origin_chat_id: ChatId::random(),
            },
        ] {
            assert!(!message.is_deletable(true), "{message:?}");
            assert!(message.is_deletable(false), "{message:?}");
        }
    }

    #[test]
    fn other_system_messages_are_deletable() {
        for message in [
            SystemMessage::Add(Some(user()), user()),
            SystemMessage::Remove(Some(user()), user()),
            SystemMessage::AcceptedConnectionRequest {
                contact: user(),
                user_handle: None,
            },
            SystemMessage::ConnectionRequestExpired,
            SystemMessage::Onboarded,
        ] {
            assert!(message.is_deletable(false), "{message:?}");
        }
    }
}
