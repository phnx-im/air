// SPDX-FileCopyrightText: 2023 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Implements the protocol logic of the client component

#![warn(clippy::large_futures)]

mod chats;
pub mod clients;
mod contacts;
pub mod db;
mod groups;
mod job;
mod key_stores;
pub mod link_preview;
pub mod outbound_service;
pub(crate) mod privacy_pass;
mod user_profiles;
mod usernames;
mod utils;

pub use crate::{
    chats::{
        Chat, ChatAttributes, ChatId, ChatMuted, ChatStatus, ChatType, InactiveChat, MessageDraft,
        UnreadCounts,
        connection_requests::StoredRequest,
        messages::{
            ChatMessage, ContentMessage, ErrorMessage, EventMessage, InReplyToMessage, Message,
            MessageId, SystemMessage,
            content::{
                MimiContentExt, PartIndex, TextFormat, VisitedPart,
                media_type::{self, MediaType},
            },
            edit::{EDIT_WINDOW, MAX_EDITS, MessageEditError, MessageVersion},
            mentions::MARKDOWN_OPTIONS,
        },
        notification_rebuild::ChatNotificationEntry,
        pending::AcceptContactRequestError,
        reactions::LastReaction,
        summary::ChatSummary,
    },
    clients::{
        AccountDeletionStatus, MarkChatAsRead,
        add_contact::AddUsernameContactError,
        attachment::{
            AttachmentContent, AttachmentId, AttachmentInfo, AttachmentStatus, AttachmentThumbnail,
            AttachmentUrl, AttachmentUrlParseError, MessageAttachments, ProvisionAttachmentError,
            UploadTaskError,
            progress::{AttachmentProgress, AttachmentProgressEvent},
            stage::{AttachmentFile, StagedAttachment},
        },
        block_contact::BlockedContactError,
        compose::{
            ComposedLinkPreview, ComposedMessage, MAX_ATTACHMENTS, MessageComposer, UploadHandle,
        },
        contact_verification::ContactVerificationStatus,
        debug_info::{TimedTaskDebugInfo, UserDebugInfo},
        invitation_code::{InvitationCode, RequestInvitationCodeError},
        invite_users::InviteUsersResult,
        linked_devices::{LinkedDevicesSetting, current_platform},
        own_client_info::UnlinkReason,
        safety_code::SafetyCode,
        user_settings::{
            DefaultEmojiSkinToneSetting, DeleteExpiredContactRequestsSetting, DeveloperModeSetting,
            ExperimentalFeaturesSetting, GenerateLinkPreviewsSetting,
            LimitAnimatedImagesLoopsSetting, ReadReceiptsSetting, UserSetting,
        },
    },
    contacts::{Contact, ContactType, PartialContact, TargetedMessageContact},
    groups::debug_info::{
        AirComponentDebugInfo, AppDataDebugInfo, DebugCapabilities, EncryptedGroupTitleDebugInfo,
        ExternalGroupProfileDebugInfo, GroupDataDebugInfo, GroupDebugInfo, PqGroupDebugInfo,
        RequiredDebugCapabilities,
    },
    outbound_service::resync::{ResyncDebugInfo, ResyncStatus},
    privacy_pass::TokenId,
    user_profiles::{Asset, DisplayName, DisplayNameError, UserProfile},
    usernames::UsernameRecord,
    utils::{
        image::{SourceThumbnail, image_is_animated},
        persistence::{delete_client_database, delete_databases, open_client_db},
    },
};

pub use airprotos::client::self_group::LinkedDevice;

#[cfg(feature = "test_utils")]
pub use crate::groups::self_group::SelfGroup;
#[cfg(feature = "test_utils")]
pub use crate::job::create_chat::ProfileFormat;
