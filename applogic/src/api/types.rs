// SPDX-FileCopyrightText: 2023 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Types exposed to the Flutter app
//!
//! Some types are mirrored, especially identifiers. All types that are not mirrored are prefixed
//! with `Ui`.

use std::fmt;

// Re-export for FRB-reasons
pub(crate) use aircommon::identifiers::{Username, UsernameValidationError};
pub(crate) use aircoreclient::{AddUsernameContactError, ChatId, MessageId};
pub(crate) use airprotos::client::component::AirFeatures;

use aircommon::identifiers::UserId;
use aircoreclient::{
    Asset, ChatAttributes, ChatMessage, ChatMuted, ChatStatus, ChatType, Contact,
    ContactVerificationStatus, ContentMessage, DisplayName, ErrorMessage, EventMessage,
    InReplyToMessage, InactiveChat, LastReaction, Message, MessageAttachments, MessageDraft,
    MessageVersion, SourceThumbnail, SystemMessage, TargetedMessageContact, UserProfile,
    clients::CoreUser,
};
use chrono::{DateTime, Local, Utc};
use flutter_rust_bridge::frb;
use indexmap::IndexMap;
use mimi_content::MessageStatus;
use tokio::task::spawn_blocking;
use uuid::Uuid;

use crate::api::{
    markdown::MessageContent,
    message_content::{UiMimiContent, UiMimiId, UnresolvedMimiContent},
};
use crate::message_content::MimiContentExt as _;

/// Decoded pixels of an image to attach.
///
/// Only goes from Dart to Rust: Flutter decodes the image and hands the
/// pixels over with the attachment.
///
/// `rgba` holds `width` x `height` straight RGBA pixels of the upright image,
/// or of the first frame of an animated one. The thumbnail of the attachment
/// is made from them, so more than 1024 pixels on the long edge are not
/// needed.
pub struct UiImagePixels {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

impl UiImagePixels {
    pub(crate) async fn into_thumbnail(self) -> anyhow::Result<SourceThumbnail> {
        let Self {
            width,
            height,
            rgba,
        } = self;
        spawn_blocking(move || SourceThumbnail::from_rgba(width, height, rgba)).await?
    }
}

/// Mode for deleting a message
#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash)]
#[frb(dart_metadata = ("freezed"))]
pub enum DeleteMode {
    /// Delete message locally only (sender still sees it)
    ForMe,
    /// Delete message for all participants (only available for own messages)
    ForEveryone,
}

/// Mirror of the [`ChatId`] type
#[doc(hidden)]
#[frb(mirror(ChatId))]
#[frb(dart_code = "
    @override
    String toString() => 'ChatId($uuid)';
")]
pub struct _ChatId {
    pub uuid: Uuid,
}

/// UI representation of an [`UserId`]
#[derive(Debug, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
#[frb(dart_code = "
    @override
    String toString() => '$uuid@$domain';
")]
pub struct UiUserId {
    pub uuid: Uuid,
    pub domain: String,
}

/// UI representation of a [`UsernameValidationError`]
#[frb(mirror(UsernameValidationError))]
pub enum _UsernameValidationError {
    TooShort,
    TooLong,
    InvalidCharacter,
    ConsecutiveDashes,
    LeadingDigit,
}

impl From<UserId> for UiUserId {
    fn from(user_id: UserId) -> Self {
        let (uuid, domain) = user_id.into_parts();
        Self {
            uuid,
            domain: domain.into(),
        }
    }
}

impl From<UiUserId> for UserId {
    fn from(user_id: UiUserId) -> Self {
        UserId::new(
            user_id.uuid,
            user_id.domain.parse().expect("logic error: invalid data"),
        )
    }
}

/// Details of a chat
#[derive(Debug, Clone, PartialEq)]
#[frb(type_64bit_int)]
pub struct UiChatDetails {
    pub id: ChatId,
    pub status: UiChatStatus,
    pub chat_type: UiChatType,
    pub last_used: Option<DateTime<Local>>,
    pub unread_messages: usize,
    pub unread_mentions: usize,
    pub last_message: Option<UiChatMessage>,
    pub last_reaction: Option<UiLastReaction>,
    pub draft: Option<UiMessageDraft>,
    pub is_apq: bool,
    pub is_self_chat: bool,
    pub muted_until: Option<UiChatMuted>,
    pub pending_commit_failed: bool,
    pub resync_failed: bool,
    /// When the open contact request the chat shows expires. For incoming
    /// requests, that is the sender's newest request.
    pub contact_request_expires_at: Option<DateTime<Utc>>,
}

impl UiChatDetails {
    pub(crate) fn connection_user_id(&self) -> Option<&UiUserId> {
        match &self.chat_type {
            UiChatType::Connection(profile)
            | UiChatType::TargetedMessageConnection(profile)
            | UiChatType::PendingConnection(profile) => Some(&profile.user_id),
            UiChatType::HandleConnection(_) | UiChatType::Group(_) => None,
        }
    }
}

/// UI representation of a [`MessageDraft`]
#[derive(Debug, Clone, PartialEq)]
#[doc(hidden)]
#[frb(dart_metadata = ("freezed"))]
pub struct UiMessageDraft {
    pub message: String,
    pub preview_text: String,
    pub editing_id: Option<MessageId>,
    pub in_reply_to: Option<(UiMimiId, UiInReplyToMessage)>,
    pub updated_at: DateTime<Utc>,
    pub is_committed: bool,
}

impl UiMessageDraft {
    pub(crate) fn empty() -> Self {
        Self {
            message: String::new(),
            preview_text: String::new(),
            in_reply_to: None,
            editing_id: None,
            updated_at: Utc::now(),
            is_committed: false,
        }
    }

    pub(crate) fn set_message(&mut self, message: String) {
        self.preview_text = Self::preview_text_of(&message);
        self.message = message;
    }

    fn preview_text_of(message: &str) -> String {
        MessageContent::parse_markdown(message)
            .preview_text(message)
            .unwrap_or_default()
    }

    pub(crate) fn to_draft_without_content(&self) -> MessageDraft {
        // we clone inside because we ignore the MIMI content (optimisation), so do not change this method to self
        MessageDraft {
            message: self.message.clone(),
            in_reply_to: self
                .in_reply_to
                .as_ref()
                .map(|(mimi_id, _)| ((*mimi_id).into(), None)),
            editing_id: self.editing_id,
            updated_at: self.updated_at,
            is_committed: self.is_committed,
        }
    }
}

impl From<MessageDraft> for UiMessageDraft {
    fn from(
        MessageDraft {
            message,
            editing_id,
            in_reply_to,
            updated_at,
            is_committed,
        }: MessageDraft,
    ) -> Self {
        UiMessageDraft {
            preview_text: Self::preview_text_of(&message),
            message,
            in_reply_to: in_reply_to.map(|(mimi_id, irt)| {
                (
                    mimi_id.into(),
                    irt.map_or(UiInReplyToMessage::NotFound, From::from),
                )
            }),
            editing_id,
            updated_at,
            is_committed,
        }
    }
}

/// UI representation of a [`InReplyToMessage`]
#[derive(Debug, Clone, PartialEq, Eq)]
#[doc(hidden)]
#[frb(dart_metadata = ("freezed"))]
pub enum UiInReplyToMessage {
    NotFound,
    Resolved {
        message_id: MessageId,
        sender: UiUserId,
        mimi_content: UiMimiContent,
        /// Mentions of chat members in the replied-to message
        mentions: Vec<UiUserId>,
    },
}

impl From<InReplyToMessage> for UiInReplyToMessage {
    fn from(in_reply_to: InReplyToMessage) -> Self {
        Self::Resolved {
            message_id: in_reply_to.message_id,
            sender: in_reply_to.sender.into(),
            mimi_content: UnresolvedMimiContent::from(in_reply_to.mimi_content.unwrap_or_default())
                .resolve(Some(&in_reply_to.attachments)),
            mentions: in_reply_to.mentions.into_iter().map(From::from).collect(),
        }
    }
}

/// Status of a chat
///
/// A chat can be inactive or active, or blocked in case this is a 1:1 chat and the contact is
/// blocked.
#[derive(Eq, PartialEq, Debug, Clone, Hash)]
pub enum UiChatStatus {
    Pending,
    Inactive(UiInactiveChat),
    Active,
    Blocked,
}

impl From<ChatStatus> for UiChatStatus {
    fn from(status: ChatStatus) -> Self {
        match status {
            ChatStatus::Pending => UiChatStatus::Pending,
            ChatStatus::Inactive(inactive) => {
                UiChatStatus::Inactive(UiInactiveChat::from(inactive))
            }
            ChatStatus::Active => UiChatStatus::Active,
            ChatStatus::Blocked => UiChatStatus::Blocked,
        }
    }
}

/// Inactive chat with past members
#[derive(Eq, PartialEq, Debug, Clone, Hash)]
pub struct UiInactiveChat {
    pub past_members: Vec<UiUserId>,
}

impl From<InactiveChat> for UiInactiveChat {
    fn from(inactive: InactiveChat) -> Self {
        Self {
            past_members: inactive
                .past_members()
                .iter()
                .cloned()
                .map(From::from)
                .collect(),
        }
    }
}

/// Type of a chat
#[derive(Debug, Clone, Eq, PartialEq, Hash)]
pub enum UiChatType {
    /// A connection chat which was established via a username and is not yet confirmed by
    /// the other party.
    HandleConnection(UiUsername),
    /// A connection chat that is confirmed by the other party and for which we have
    /// received the necessary secrets.
    Connection(UiUserProfile),
    /// A connection chat that was established via a targeted message and is not yet confirmed by
    /// the other party.
    TargetedMessageConnection(UiUserProfile),
    /// A group chat, that is, it can contains multiple participants.
    Group(UiChatAttributes),
    /// Incoming connection chat request that is not yet confirmed by us.
    PendingConnection(UiUserProfile),
}

impl UiChatType {
    /// Converts [`ChatType`] to [`UiChatType`] but also load the corresponding
    /// user profile.
    ///
    /// If the user profile cannot be loaded, or is not set, a minimal user profile is returned
    /// with the display name derived from the client id.
    #[frb(ignore)]
    pub(crate) async fn load_from_chat_type(core_user: &CoreUser, chat_type: ChatType) -> Self {
        match chat_type {
            ChatType::HandleConnection(handle) => Self::HandleConnection(UiUsername::from(handle)),
            ChatType::Connection(user_id) => {
                let user_profile = core_user.user_profile(&user_id).await;
                let profile = UiUserProfile::from_profile(user_profile);
                Self::Connection(profile)
            }
            ChatType::TargetedMessageConnection(user_id) => {
                let user_profile = core_user.user_profile(&user_id).await;
                let profile = UiUserProfile::from_profile(user_profile);
                Self::TargetedMessageConnection(profile)
            }
            ChatType::Group(attributes) => Self::Group(attributes.into()),
            ChatType::PendingConnection(user_id) => {
                let user_profile = core_user.user_profile(&user_id).await;
                let profile = UiUserProfile::from_profile(user_profile);
                Self::PendingConnection(profile)
            }
        }
    }
}

/// Attributes of a group chat
#[derive(Debug, Clone, Hash, Eq, PartialEq)]
pub struct UiChatAttributes {
    /// Title of the chat
    pub title: String,
    /// Optional picture of the chat
    pub picture: Option<ImageData>,
}

impl From<ChatAttributes> for UiChatAttributes {
    fn from(ChatAttributes { title, picture }: ChatAttributes) -> Self {
        Self {
            title,
            picture: picture.map(ImageData::from_bytes),
        }
    }
}

#[derive(Debug, Clone, Hash, Eq, PartialEq)]
#[frb(dart_metadata = ("freezed"))]
pub enum UiChatMuted {
    Until(DateTime<Utc>),
    Forever,
}

impl From<ChatMuted> for UiChatMuted {
    fn from(m: ChatMuted) -> Self {
        match m {
            ChatMuted::Until(dt) => Self::Until(dt),
            ChatMuted::Forever => Self::Forever,
        }
    }
}

impl From<UiChatMuted> for ChatMuted {
    fn from(m: UiChatMuted) -> Self {
        match m {
            UiChatMuted::Until(dt) => Self::Until(dt),
            UiChatMuted::Forever => Self::Forever,
        }
    }
}

/// Mirror of the [`MessageId`] type
#[doc(hidden)]
#[frb(mirror(MessageId))]
#[frb(dart_code = "
    @override
    String toString() => 'MessageId($uuid)';
")]
pub struct _MessageId {
    pub uuid: Uuid,
}

/// UI representation of a [`LastReaction`]
#[derive(Debug, Clone, Eq, PartialEq, Hash)]
#[frb(dart_metadata = ("freezed"))]
pub struct UiLastReaction {
    pub reactor: UiUserId,
    pub emoji: String,
}

impl From<LastReaction> for UiLastReaction {
    fn from(LastReaction { reactor, emoji }: LastReaction) -> Self {
        Self {
            reactor: reactor.into(),
            emoji,
        }
    }
}

/// An emoji reaction on a message, aggregated across the users who applied it.
#[derive(Debug, Clone, Eq, PartialEq, Hash)]
#[frb(dart_metadata = ("freezed"))]
pub struct UiReaction {
    pub emoji: String,
    pub users: Vec<UiUserId>,
}

/// A message in a chat
#[derive(Debug, Clone, Eq, PartialEq)]
#[frb(dart_metadata = ("freezed"))]
pub struct UiChatMessage {
    pub chat_id: ChatId,
    pub id: MessageId,
    pub timestamp: DateTime<Local>,
    pub message: UiMessage,
    pub in_reply_to_message: Option<UiInReplyToMessage>,
    pub status: UiMessageStatus,
    pub reactions: Vec<UiReaction>,
    /// Mentions of chat members, captured when the message was received,
    /// sent or edited
    pub mentions: Vec<UiUserId>,
}

/// Aggregate raw per-user reactions into per-emoji groups, preserving the order
/// in which each emoji first appears.
fn aggregate_reactions(reactions: &IndexMap<String, Vec<UserId>>) -> Vec<UiReaction> {
    reactions
        .iter()
        .map(|(emoji, users)| UiReaction {
            emoji: emoji.clone(),
            users: users.iter().cloned().map(From::from).collect(),
        })
        .collect()
}

#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash)]
pub enum UiMessageStatus {
    Sending,
    /// The message was sent to the server.
    Sent,
    /// The message was received by at least one user in the chat.
    Delivered,
    /// The message was read by at least one user in the chat.
    Read,
    /// The message was hidden because it is from a blocked contact.
    Hidden,
    /// Sending the message failed.
    Error,
    /// The message was deleted and only its placeholder remains.
    Deleted,
}

impl UiChatMessage {
    pub(crate) fn from_message(
        mut chat_message: ChatMessage,
        attachments: Option<&MessageAttachments>,
    ) -> Self {
        // A deleted message has nothing to report but the deletion. The
        // deletion is derived from the content rather than the stored status,
        // which peer reports could overwrite before the store guarded against
        // that.
        let is_deleted = chat_message.message().is_deleted();
        let status = match chat_message.status() {
            _ if is_deleted => UiMessageStatus::Deleted,
            MessageStatus::Error => UiMessageStatus::Error,
            MessageStatus::Read => UiMessageStatus::Read,
            MessageStatus::Delivered => UiMessageStatus::Delivered,
            MessageStatus::Hidden => UiMessageStatus::Hidden,
            _ if !chat_message.is_sent() => UiMessageStatus::Sending,
            _ => UiMessageStatus::Sent,
        };

        let in_reply_to_message = chat_message.take_in_reply_to().map(|irt| match irt {
            (_, Some(in_reply_to)) => in_reply_to.into(),
            // this means we have a reference but couldn't load the contents
            // (i.e. deleted for me, or in past history after joining).
            (_, None) => UiInReplyToMessage::NotFound,
        });

        let chat_id = chat_message.chat_id();
        let id = chat_message.id();
        let timestamp = chat_message.timestamp().with_timezone(&Local);
        let reactions = aggregate_reactions(chat_message.reactions());
        let edit_allowance = EditAllowance::of(&chat_message);
        let mentions = chat_message
            .mentions()
            .iter()
            .cloned()
            .map(From::from)
            .collect();
        let message = chat_message.into_message();

        Self {
            chat_id,
            id,
            timestamp,
            message: UiMessage::from_message(message, attachments, edit_allowance),
            in_reply_to_message,
            status,
            reactions,
            mentions,
        }
    }

    /// Converts a message whose attachments the caller will not open, and whose
    /// local attachment ids it therefore has no reason to load.
    ///
    /// The attachments themselves do not survive this, but
    /// [`UiMimiContent::preview_text`] does.
    pub(crate) fn from_message_without_attachments(message: ChatMessage) -> Self {
        Self::from_message(message, None)
    }
}

/// The actual message in a chat
///
/// Can be either a message to display (e.g. a system message) or a message from a user.
#[derive(Debug, Clone, Eq, PartialEq)]
#[frb(dart_metadata = ("freezed"))]
pub enum UiMessage {
    Content(Box<UiContentMessage>),
    Display(UiEventMessage),
}

impl UiMessage {
    fn from_message(
        message: Message,
        attachments: Option<&MessageAttachments>,
        edit_allowance: EditAllowance,
    ) -> Self {
        match message {
            Message::Content(content_message) => UiMessage::Content(Box::new(
                UiContentMessage::from_message(*content_message, attachments, edit_allowance),
            )),
            Message::Event(display_message) => {
                UiMessage::Display(UiEventMessage::from(display_message))
            }
        }
    }
}

/// Content of a message including the sender and whether it was sent
#[derive(Debug, Clone, Eq, PartialEq)]
#[frb(dart_metadata = ("freezed"))]
pub struct UiContentMessage {
    pub sender: UiUserId,
    pub sent: bool,
    pub content: UiMimiContent,
    pub edited: bool,
    /// Until when the sender can edit the message, `None` once they cannot
    /// edit it anymore.
    #[frb(default = "null")]
    pub editable_until: Option<DateTime<Local>>,
    /// How many more times the sender can edit the message.
    #[frb(default = 0)]
    pub edits_left: u32,
}

impl UiContentMessage {
    fn from_message(
        content_message: ContentMessage,
        attachments: Option<&MessageAttachments>,
        edit_allowance: EditAllowance,
    ) -> Self {
        let sent = content_message.was_sent();
        let edited = content_message.edited_at().is_some();
        let (sender, content) = content_message.into_sender_and_content();
        Self {
            sender: sender.into(),
            sent,
            edited,
            content: UnresolvedMimiContent::from(content).resolve(attachments),
            editable_until: edit_allowance.until,
            edits_left: edit_allowance.edits_left,
        }
    }
}

/// How long and how often the sender can still edit a message
#[derive(Debug, Clone, Copy)]
#[frb(ignore)]
struct EditAllowance {
    until: Option<DateTime<Local>>,
    edits_left: u32,
}

impl EditAllowance {
    fn of(message: &ChatMessage) -> Self {
        let has_editable_body = message
            .message()
            .mimi_content()
            .is_some_and(|content| content.editable_body().is_some());
        Self {
            until: message
                .editable_until()
                .filter(|_| has_editable_body)
                .map(|until| until.with_timezone(&Local)),
            edits_left: message.edits_left(),
        }
    }
}

/// One version of a message, see [`MessageVersion`]
#[derive(Debug, Clone, PartialEq, Eq)]
#[frb(dart_metadata = ("freezed"))]
pub struct UiMessageVersion {
    pub content: UiMimiContent,
    /// When the original was sent, or when the edit was made.
    pub created_at: DateTime<Local>,
}

impl From<MessageVersion> for UiMessageVersion {
    fn from(
        MessageVersion {
            content,
            created_at,
        }: MessageVersion,
    ) -> Self {
        Self {
            content: UnresolvedMimiContent::from(content).resolve(None),
            created_at: created_at.with_timezone(&Local),
        }
    }
}

/// Event message (e.g. a message from the system)
#[derive(Debug, Clone, Eq, PartialEq, Hash)]
#[frb(dart_metadata = ("freezed"))]
pub enum UiEventMessage {
    System(UiSystemMessage),
    Error(UiErrorMessage),
}

impl From<EventMessage> for UiEventMessage {
    fn from(event_message: EventMessage) -> Self {
        match event_message {
            EventMessage::System(message) => UiEventMessage::System(message.into()),
            EventMessage::Error(message) => UiEventMessage::Error(message.into()),
        }
    }
}

/// System message
#[derive(Debug, Clone, Eq, PartialEq, Hash)]
#[frb(dart_metadata = ("freezed"))]
pub enum UiSystemMessage {
    Add(Option<UiUserId>, UiUserId),
    Remove(Option<UiUserId>, UiUserId),
    ChangeTitle(UiUserId, String, String),
    ChangePicture(UiUserId),
    ReceivedHandleConnectionRequest {
        sender: UiUserId,
        username: UiUsername,
    },
    ReceivedDirectConnectionRequest {
        sender: UiUserId,
        group_chat: UiRequestGroupChat,
    },
    AcceptedConnectionRequest {
        sender: UiUserId,
        username: Option<UiUsername>,
    },
    ReceivedConnectionConfirmation {
        sender: UiUserId,
        username: Option<UiUsername>,
    },
    NewHandleConnectionChat(UiUsername),
    NewDirectConnectionChat(UiUserId),
    CreateGroup(UiUserId),
    DeleteGroup(UiUserId),
    Onboarded,
    DeviceLinked(Uuid),
    DeviceUnlinked(Uuid),
    ReceivedAdditionalUsernameConnectionRequest {
        sender: UiUserId,
        username: UiUsername,
    },
    ReceivedAdditionalDirectConnectionRequest {
        sender: UiUserId,
        group_chat: UiRequestGroupChat,
    },
    SelfChatCreated,
    /// The origin chat may be gone, or not on this device yet.
    SentDirectConnectionRequest {
        recipient: UiUserId,
        origin_chat_id: ChatId,
    },
    ConnectionRequestUnavailable,
    ConnectionRequestExpired,
    SentConnectionRequestExpired,
    SentConnectionRequestAlreadyConnected {
        contact: UiUserId,
    },
    ContactVerified {
        contact: UiUserId,
    },
    ContactUnverified {
        contact: UiUserId,
    },
}

/// The group chat a connection request came through.
#[derive(Debug, Clone, Eq, PartialEq, Hash)]
#[frb(dart_metadata = ("freezed"))]
pub enum UiRequestGroupChat {
    /// The title, from a message stored before the chat id was kept.
    Title(String),
    /// Looked up when shown. The chat may be gone, or not on this device yet.
    Chat(ChatId),
}

impl From<SystemMessage> for UiSystemMessage {
    fn from(system_message: SystemMessage) -> Self {
        match system_message {
            SystemMessage::Add(adder, added) => {
                UiSystemMessage::Add(adder.map(Into::into), added.into())
            }
            SystemMessage::Remove(remover, removed) => {
                UiSystemMessage::Remove(remover.map(Into::into), removed.into())
            }
            SystemMessage::ChangeTitle {
                user_id,
                old_title,
                new_title,
            } => UiSystemMessage::ChangeTitle(user_id.into(), old_title, new_title),
            SystemMessage::ChangePicture(user_id) => UiSystemMessage::ChangePicture(user_id.into()),
            SystemMessage::NewHandleConnectionChat(user_handle) => {
                UiSystemMessage::NewHandleConnectionChat(user_handle.into())
            }
            SystemMessage::AcceptedConnectionRequest {
                contact,
                user_handle,
            } => UiSystemMessage::AcceptedConnectionRequest {
                sender: contact.into(),
                username: user_handle.map(Into::into),
            },
            SystemMessage::ReceivedConnectionConfirmation {
                sender,
                user_handle,
            } => UiSystemMessage::ReceivedConnectionConfirmation {
                sender: sender.into(),
                username: user_handle.map(Into::into),
            },
            SystemMessage::ReceivedHandleConnectionRequest {
                sender,
                user_handle,
            } => UiSystemMessage::ReceivedHandleConnectionRequest {
                sender: sender.into(),
                username: user_handle.into(),
            },
            SystemMessage::ReceivedDirectConnectionRequest { sender, chat_name } => {
                UiSystemMessage::ReceivedDirectConnectionRequest {
                    sender: sender.into(),
                    group_chat: UiRequestGroupChat::Title(chat_name),
                }
            }
            SystemMessage::ReceivedGroupConnectionRequest {
                sender,
                origin_chat_id,
            } => UiSystemMessage::ReceivedDirectConnectionRequest {
                sender: sender.into(),
                group_chat: UiRequestGroupChat::Chat(origin_chat_id),
            },
            SystemMessage::NewDirectConnectionChat(user_id) => {
                UiSystemMessage::NewDirectConnectionChat(user_id.into())
            }
            SystemMessage::CreateGroup(user_id) => UiSystemMessage::CreateGroup(user_id.into()),
            SystemMessage::DeleteGroup(deleter) => UiSystemMessage::DeleteGroup(deleter.into()),
            SystemMessage::Onboarded => UiSystemMessage::Onboarded,
            SystemMessage::DeviceLinked(client_id) => UiSystemMessage::DeviceLinked(client_id),
            SystemMessage::DeviceUnlinked(client_id) => UiSystemMessage::DeviceUnlinked(client_id),
            SystemMessage::ReceivedAdditionalUsernameConnectionRequest { sender, username } => {
                UiSystemMessage::ReceivedAdditionalUsernameConnectionRequest {
                    sender: sender.into(),
                    username: username.into(),
                }
            }
            SystemMessage::ReceivedAdditionalDirectConnectionRequest { sender, chat_name } => {
                UiSystemMessage::ReceivedAdditionalDirectConnectionRequest {
                    sender: sender.into(),
                    group_chat: UiRequestGroupChat::Title(chat_name),
                }
            }
            SystemMessage::SelfChatCreated => UiSystemMessage::SelfChatCreated,
            SystemMessage::ReceivedAdditionalGroupConnectionRequest {
                sender,
                origin_chat_id,
            } => UiSystemMessage::ReceivedAdditionalDirectConnectionRequest {
                sender: sender.into(),
                group_chat: UiRequestGroupChat::Chat(origin_chat_id),
            },
            SystemMessage::SentGroupConnectionRequest {
                recipient,
                origin_chat_id,
            } => UiSystemMessage::SentDirectConnectionRequest {
                recipient: recipient.into(),
                origin_chat_id,
            },
            SystemMessage::ConnectionRequestUnavailable => {
                UiSystemMessage::ConnectionRequestUnavailable
            }
            SystemMessage::ConnectionRequestExpired => UiSystemMessage::ConnectionRequestExpired,
            SystemMessage::SentConnectionRequestExpired => {
                UiSystemMessage::SentConnectionRequestExpired
            }
            SystemMessage::SentConnectionRequestAlreadyConnected { contact } => {
                UiSystemMessage::SentConnectionRequestAlreadyConnected {
                    contact: contact.into(),
                }
            }
            SystemMessage::ContactVerified { contact } => UiSystemMessage::ContactVerified {
                contact: contact.into(),
            },
            SystemMessage::ContactUnverified { contact } => UiSystemMessage::ContactUnverified {
                contact: contact.into(),
            },
        }
    }
}

/// Error message
#[derive(Debug, Clone, Eq, PartialEq, Hash)]
#[frb(dart_metadata = ("freezed"))]
pub struct UiErrorMessage {
    pub message: String,
}

impl From<ErrorMessage> for UiErrorMessage {
    fn from(error_message: ErrorMessage) -> Self {
        Self {
            message: error_message.into(),
        }
    }
}

/// Contact of the logged-in user
#[derive(Debug, Clone, Hash, PartialEq, Eq)]
pub struct UiContact {
    pub user_id: UiUserId,
    pub chat_id: ChatId,
    pub supported_features: Option<AirFeatures>,
}

impl From<Contact> for UiContact {
    fn from(contact: Contact) -> Self {
        Self {
            user_id: contact.user_id.into(),
            chat_id: contact.chat_id,
            supported_features: contact.supported_features,
        }
    }
}

impl From<TargetedMessageContact> for UiContact {
    fn from(contact: TargetedMessageContact) -> Self {
        Self {
            user_id: contact.user_id.into(),
            chat_id: contact.chat_id,
            supported_features: None,
        }
    }
}

/// Mirror of the [`AddUsernameContactError`] type
#[doc(hidden)]
#[frb(mirror(AddUsernameContactError))]
pub enum _AddUsernameContactError {
    UsernameNotFound,
    DuplicateRequest,
    OwnUsername,
    RateLimited,
}

/// Profile of a user
#[derive(Eq, PartialEq, Debug, Clone, Hash)]
pub struct UiUserProfile {
    /// ID of the user
    pub user_id: UiUserId,
    /// Display name
    pub display_name: String,
    /// Optional profile picture
    pub profile_picture: Option<ImageData>,
}

impl UiUserProfile {
    pub(crate) fn from_profile(user_profile: UserProfile) -> Self {
        Self {
            user_id: user_profile.user_id.into(),
            display_name: user_profile.display_name.into_string(),
            profile_picture: user_profile.profile_picture.map(ImageData::from_asset),
        }
    }

    pub(crate) fn from_user_id(user_id: UserId) -> Self {
        let display_name = DisplayName::from_user_id(&user_id);
        Self {
            user_id: user_id.into(),
            display_name: display_name.into_string(),
            profile_picture: None,
        }
    }
}

/// Whether the user marked another user as verified
#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash)]
pub enum UiContactVerification {
    Unverified,
    Verified,
}

impl From<ContactVerificationStatus> for UiContactVerification {
    fn from(status: ContactVerificationStatus) -> Self {
        match status {
            ContactVerificationStatus::Unverified => Self::Unverified,
            ContactVerificationStatus::Verified => Self::Verified,
        }
    }
}

/// Image binary data together with its hashsum
///
/// Two images are considered equal in Dart if they have the same hashsum.
#[derive(Clone, PartialEq, Eq, Hash)]
#[frb(
    non_hash,
    non_eq,
    dart_code = "
    @override
    String toString() => 'ImageData(hash: $hash, len: ${data.length})';

    @override
    int get hashCode => hash.hashCode;

    @override
    bool operator ==(Object other) =>
      identical(this, other) ||
      other is ImageData &&
          runtimeType == other.runtimeType &&
          hash == other.hash;
"
)]
pub struct ImageData {
    /// The image data
    pub(crate) data: Vec<u8>,
    /// Opaque hash of the image data as hex string
    pub(crate) hash: String,
}

impl fmt::Debug for ImageData {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ImageData")
            .field("data", &self.data.len())
            .field("hash", &self.hash)
            .finish()
    }
}

impl ImageData {
    pub(crate) fn from_bytes(data: Vec<u8>) -> Self {
        let hash = Self::compute_hash(&data);
        Self { data, hash }
    }

    pub(crate) fn from_asset(asset: Asset) -> Self {
        match asset {
            Asset::Value(bytes) => Self::from_bytes(bytes),
        }
    }

    /// Computes opaque hashsum of the data and returns it as a hex string.
    #[frb(sync, positional)]
    pub fn compute_hash(bytes: &[u8]) -> String {
        let hash = blake3::hash(bytes);
        hash.to_hex().to_string()
    }
}

/// Client record of a user
///
/// Each user has a client record which identifies the users database. One user can have multiple
/// client records identifying different client in a multi-client setup.
#[derive(Debug)]
pub struct UiClientRecord {
    pub(crate) client_record_id: Uuid,
    /// The unique identifier of the user
    pub(crate) user_id: UiUserId,
    pub(crate) created_at: DateTime<Utc>,
    pub(crate) user_profile: UiUserProfile,
    pub(crate) is_finished: bool,
}

#[derive(Debug, Clone, Eq, PartialEq, Hash)]
#[frb(dart_metadata = ("freezed"))]
pub struct UiUsername {
    pub(crate) plaintext: String,
}

impl UiUsername {
    /// Returns `None` if the username is valid, otherwise returns an error message why it is
    /// invalid.
    #[frb(sync)]
    pub fn validation_error(&self) -> Option<UsernameValidationError> {
        if let Err(error) = Username::new(self.plaintext.clone()) {
            Some(error)
        } else {
            None
        }
    }
}

impl From<Username> for UiUsername {
    fn from(username: Username) -> Self {
        Self {
            plaintext: username.into_plaintext(),
        }
    }
}

#[frb(unignore)]
#[frb(mirror(AirFeatures))]
#[frb(dart_metadata = ("freezed"))]
struct _AirFeatures {
    pub encrypted_group_profiles: bool,
    pub empty_connection_group_attributes: bool,
    pub pq_groups: bool,
    pub apq_connection_groups: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn set_message_updates_draft_preview() {
        let mut draft = UiMessageDraft::empty();
        draft.set_message("**draft** with [a link](https://example.com)".to_owned());
        assert_eq!(draft.preview_text, "draft with a link");

        draft.set_message(String::new());
        assert_eq!(draft.preview_text, "");
    }

    #[test]
    fn stored_draft_gets_preview() {
        let draft = UiMessageDraft::from(MessageDraft {
            message: "_stored_".to_owned(),
            ..MessageDraft::empty()
        });
        assert_eq!(draft.preview_text, "stored");
    }
}
