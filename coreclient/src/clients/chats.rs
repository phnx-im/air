// SPDX-FileCopyrightText: 2023 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

use std::collections::HashMap;

use aircommon::{
    identifiers::{MimiId, UserId},
    time::TimeStamp,
};
use anyhow::{Context, Result, anyhow, bail};
use chrono::{DateTime, Utc};
use mimi_room_policy::VerifiedRoomState;
use tracing::{debug, error};

use crate::{
    ChatAttributes, ChatStatus, ChatType, MessageDraft, MessageId, UserProfile,
    chats::{
        Chat,
        messages::{
            ChatMessage,
            edit::{MessageVersion, load_versions},
        },
        notification_rebuild::ChatNotificationRebuildSet,
        persistence,
    },
    groups::Group,
    job::{
        JobError, chat_operation::ChatOperation, create_chat::CreateChat,
        pending_chat_operation::PendingChatOperation,
    },
    utils::image::resize_profile_image,
};

use super::{ChatId, CoreUser};

impl CoreUser {
    /// Create new chat.
    ///
    /// Returns the id of the newly created chat.
    pub async fn create_chat(
        &self,
        title: String,
        picture: Option<Vec<u8>>,
        is_apq: bool,
    ) -> Result<ChatId> {
        let resized_picture = match picture {
            Some(picture) => {
                Some(tokio::task::spawn_blocking(move || resize_profile_image(&picture)).await??)
            }
            None => None,
        };

        let chat_attributes = ChatAttributes::new(title, resized_picture);
        let client_reference = self.create_own_client_reference()?;

        let job = CreateChat::new(chat_attributes, client_reference, is_apq);
        let chat_id = self.execute_job(job).await?;

        Ok(chat_id)
    }

    /// Delete the chat with the given [`ChatId`].
    ///
    /// Since this function causes the creation of an MLS commit, it can cause
    /// more than one effect on the group. As a result this function returns a
    /// vector of [`ChatMessage`]s that represents the changes to the
    /// group. Note that these returned message have already been persisted.
    pub async fn delete_chat(&self, chat_id: ChatId) -> Result<Vec<ChatMessage>> {
        let job = ChatOperation::delete_chat(chat_id);
        Ok(self.execute_job(job).await?)
    }

    /// Returns the list of all chat ids in the order they should be displayed:
    ///
    /// 1. First return all chats having a draft ordered by the timestamp of the draft, descending.
    /// 2. Then return all chats ordered by the timestamp of the last message, descending.
    pub async fn ordered_chat_ids(&self) -> anyhow::Result<Vec<ChatId>> {
        Ok(Chat::load_ordered_ids(self.db().read().await?).await?)
    }

    /// Erases the chat data with the given [`ChatId`] and parks the deletion
    /// for the user's other devices. Erasing open incoming requests declines
    /// them.
    ///
    /// Must not be called before the chat is deleted.
    pub async fn erase_chat(&self, chat_id: ChatId) -> Result<()> {
        self.db()
            .with_write_transaction(async |txn| {
                let chat = Chat::load(&mut *txn, &chat_id)
                    .await?
                    .context("missing chat for deletion")?;
                persistence::erase_and_park_deletion(txn, &chat).await
            })
            .await?;

        self.outbound_service().notify_pending_chat_operations();

        Ok(())
    }

    /// Deletes the chat on the DS and then erases it on all of the user's
    /// devices. The chat of incoming requests has no group of ours on the DS,
    /// so it is only erased, which declines the requests.
    ///
    /// Fails without a change if the DS cannot be reached. Erasing the chat
    /// would drop the parked delete, so the other members would never learn
    /// about it. Any other failure of the delete still erases the chat, so a
    /// chat whose group is broken can be removed.
    ///
    /// An outgoing request whose group is closed already is kept. Its recipient
    /// may have closed it as a contact already, and the resync the delete
    /// scheduled ends the chat with that record.
    pub async fn delete_and_erase_chat(&self, chat_id: ChatId) -> Result<()> {
        let chat = self
            .db()
            .with_read_transaction(async |txn| Chat::load(txn, &chat_id).await)
            .await?
            .with_context(|| format!("Can't find chat with id {chat_id}"))?;
        if let ChatType::PendingConnection(_) = chat.chat_type() {
            return self.erase_chat(chat_id).await;
        }
        match self.execute_job(ChatOperation::delete_chat(chat_id)).await {
            Err(JobError::GroupClosed) if chat.is_unconfirmed() => {
                self.outbound_service().notify_pending_chat_operations();
                return Ok(());
            }
            Ok(_) | Err(JobError::NotFound | JobError::GroupClosed) => {}
            Err(JobError::NetworkError) => {
                self.db()
                    .with_write_transaction(async |txn| {
                        PendingChatOperation::abandon_delete(txn, chat.group_id()).await
                    })
                    .await?;
                bail!("Failed to reach the DS to delete chat {chat_id}");
            }
            // An inactive chat has no group on the DS left to delete.
            Err(error) if matches!(chat.status(), ChatStatus::Inactive(_)) => {
                debug!(%error, "Erasing an inactive chat without a DS delete");
            }
            Err(error) => {
                error!(%error, "Failed to delete the chat on the DS, erasing it anyway");
            }
        }
        self.erase_chat(chat_id).await
    }

    pub async fn leave_chat(&self, chat_id: ChatId) -> Result<()> {
        let job = ChatOperation::leave_chat(chat_id);
        self.execute_job(job).await?;
        Ok(())
    }

    pub async fn set_chat_picture(&self, chat_id: ChatId, picture: Option<Vec<u8>>) -> Result<()> {
        let chat = self
            .db()
            .with_read_transaction(async |txn| Chat::load(txn, &chat_id).await)
            .await?
            .ok_or_else(|| {
                let id = chat_id.uuid();
                anyhow!("Can't find chat with id {id}")
            })?;
        let ChatType::Group(attributes) = chat.chat_type else {
            bail!("Cannot set picture for non-group chat");
        };

        let resized_picture_option = tokio::task::spawn_blocking(|| {
            picture.and_then(|picture| resize_profile_image(&picture).ok())
        })
        .await?;
        if resized_picture_option == attributes.picture {
            // No change
            return Ok(());
        }
        let new_attributes = ChatAttributes::new(attributes.title, resized_picture_option);

        // Update the group and send out the update
        self.update_key_with_attributes(chat_id, Some(new_attributes))
            .await?;

        Ok(())
    }

    pub async fn set_chat_title(&self, chat_id: ChatId, title: String) -> Result<()> {
        let chat = self
            .db()
            .with_read_transaction(async |txn| Chat::load(txn, &chat_id).await)
            .await?
            .ok_or_else(|| {
                let id = chat_id.uuid();
                anyhow!("Can't find chat with id {id}")
            })?;
        let ChatType::Group(attributes) = chat.chat_type else {
            bail!("Cannot set title for non-group chat");
        };
        if title == attributes.title {
            // No change
            return Ok(());
        }
        let new_attributes = ChatAttributes::new(title, attributes.picture);

        // Update the group and send out the update
        self.update_key_with_attributes(chat_id, Some(new_attributes))
            .await?;

        Ok(())
    }

    /// Mark the chat with the given [`ChatId`] as read until the given message id (including).
    ///
    /// Returns whether the chat was marked as read and the message ids of the messages that were
    /// marked as read.
    pub async fn mark_chat_as_read(
        &self,
        chat_id: ChatId,
        until: MessageId,
    ) -> anyhow::Result<(bool, Vec<(MessageId, MimiId)>)> {
        self.db()
            .with_write_transaction(async |txn| {
                Chat::mark_as_read_until_message_id(txn, chat_id, until, self.user_id())
                    .await
                    .map_err(From::from)
            })
            .await
    }

    pub async fn message(&self, message_id: MessageId) -> anyhow::Result<Option<ChatMessage>> {
        ChatMessage::load(self.db().read().await?, message_id)
            .await
            .map_err(Into::into)
    }

    /// Loads all versions of a message, oldest first, ending with the current
    /// one.
    pub async fn message_versions(
        &self,
        message_id: MessageId,
    ) -> anyhow::Result<Vec<MessageVersion>> {
        self.db()
            .with_read_transaction(async |txn| {
                let message = ChatMessage::load(&mut *txn, message_id)
                    .await?
                    .with_context(|| format!("message not found: {message_id:?}"))?;
                load_versions(txn, &message).await
            })
            .await
    }

    pub async fn first_unread_message(
        &self,
        chat_id: ChatId,
    ) -> anyhow::Result<Option<ChatMessage>> {
        self.db()
            .with_read_transaction(async |txn| {
                let chat = Chat::load(&mut *txn, &chat_id)
                    .await?
                    .with_context(|| format!("chat not found: {chat_id}"))?;
                Ok(ChatMessage::first_unread_message(
                    txn,
                    chat_id,
                    chat.last_read.into(),
                    self.user_id(),
                )
                .await?)
            })
            .await
    }

    pub async fn last_message(&self, chat_id: ChatId) -> anyhow::Result<Option<ChatMessage>> {
        Ok(ChatMessage::last_message(self.db().read().await?, chat_id).await?)
    }

    /// The last message in the chat with only what a preview shows, see
    /// [`ChatMessage::last_message_preview`].
    pub async fn last_message_preview(
        &self,
        chat_id: ChatId,
    ) -> anyhow::Result<Option<ChatMessage>> {
        Ok(ChatMessage::last_message_preview(self.db().read().await?, chat_id).await?)
    }

    /// The own last message in the chat, if it can still be edited at `now`.
    pub async fn last_editable_message(
        &self,
        chat_id: ChatId,
        now: DateTime<Utc>,
    ) -> anyhow::Result<Option<ChatMessage>> {
        let message = ChatMessage::last_content_message_by_user(
            self.db().read().await?,
            chat_id,
            self.user_id(),
        )
        .await?;
        Ok(message.filter(|message| message.editable_until().is_some_and(|until| now < until)))
    }

    pub async fn message_draft(&self, chat_id: ChatId) -> anyhow::Result<Option<MessageDraft>> {
        Ok(MessageDraft::load(self.db().read().await?, chat_id).await?)
    }

    pub async fn store_message_draft(
        &self,
        chat_id: ChatId,
        message_draft: Option<&MessageDraft>,
    ) -> anyhow::Result<()> {
        self.db()
            .with_write_transaction(async |txn| {
                if let Some(message_draft) = message_draft {
                    message_draft.store(txn, chat_id).await?;
                } else {
                    MessageDraft::delete(txn, chat_id).await?;
                }
                Ok(())
            })
            .await
    }

    /// Deletes the chat's message draft, but only the version with
    /// `updated_at`. Newer drafts stored concurrently are ignored.
    pub async fn delete_message_draft_version(
        &self,
        chat_id: ChatId,
        updated_at: DateTime<Utc>,
    ) -> anyhow::Result<()> {
        self.db()
            .with_write_transaction(async |txn| {
                MessageDraft::delete_version(txn, chat_id, updated_at).await?;
                Ok(())
            })
            .await
    }

    pub async fn commit_all_message_drafts(&self) -> anyhow::Result<()> {
        self.db()
            .with_write_transaction(async |txn| Ok(MessageDraft::commit_all(txn).await?))
            .await
    }

    pub async fn chat(&self, chat_id: &ChatId) -> Option<Chat> {
        self.db()
            .with_read_transaction(async |txn| Chat::load(txn, chat_id).await)
            .await
            .inspect_err(|error| {
                error!(%chat_id, %error, "Failed to load chat");
            })
            .ok()
            .flatten()
    }

    /// Get the most recent `number_of_messages` messages from the chat with the given [`ChatId`].
    pub async fn messages(
        &self,
        chat_id: ChatId,
        number_of_messages: usize,
    ) -> Result<Vec<ChatMessage>> {
        ChatMessage::load_multiple(self.db().read().await?, chat_id, number_of_messages as u32)
            .await
            .map_err(Into::into)
    }

    pub async fn messages_before(
        &self,
        chat_id: ChatId,
        before: TimeStamp,
        before_id: MessageId,
        limit: usize,
    ) -> anyhow::Result<(Vec<ChatMessage>, bool)> {
        Ok(ChatMessage::load_before(
            self.db().read().await?,
            chat_id,
            before,
            before_id,
            limit as u32,
        )
        .await?)
    }

    pub async fn messages_after(
        &self,
        chat_id: ChatId,
        after: TimeStamp,
        after_id: MessageId,
        limit: usize,
    ) -> anyhow::Result<(Vec<ChatMessage>, bool)> {
        Ok(ChatMessage::load_after(
            self.db().read().await?,
            chat_id,
            after,
            after_id,
            limit as u32,
        )
        .await?)
    }

    pub async fn messages_from(
        &self,
        chat_id: ChatId,
        from: TimeStamp,
        from_id: MessageId,
        limit: usize,
    ) -> anyhow::Result<(Vec<ChatMessage>, bool)> {
        Ok(ChatMessage::load_starting_from(
            self.db().read().await?,
            chat_id,
            from,
            from_id,
            limit as u32,
        )
        .await?)
    }

    pub async fn messages_around(
        &self,
        chat_id: ChatId,
        anchor: TimeStamp,
        anchor_id: MessageId,
        half_limit: usize,
    ) -> anyhow::Result<(Vec<ChatMessage>, bool, bool)> {
        Ok(ChatMessage::load_around(
            self.db().read().await?,
            chat_id,
            anchor,
            anchor_id,
            half_limit as u32,
        )
        .await?)
    }

    pub async fn load_room_state(&self, chat_id: &ChatId) -> Result<(UserId, VerifiedRoomState)> {
        if let Some(chat) = self.chat(chat_id).await
            && let Some(room_state) =
                Group::load_room_state(self.db().read().await?.as_mut(), chat.group_id()).await?
        {
            return Ok((self.user_id().clone(), room_state));
        }
        bail!("Room does not exist")
    }

    pub async fn chat_notification_rebuild_set(
        &self,
        chat_id: ChatId,
    ) -> Result<ChatNotificationRebuild> {
        let rebuild_set =
            Chat::load_notification_rebuild_set(self.db().read().await?, chat_id, self.user_id())
                .await?;

        let mut participants = HashMap::new();
        for user_id in rebuild_set.participant_ids() {
            let profile = self.user_profile(&user_id).await;
            participants.insert(user_id, profile);
        }

        let own_profile = self.own_user_profile().await?;

        Ok(ChatNotificationRebuild {
            rebuild_set,
            participants,
            own_profile,
        })
    }

    /// Advances the chat notification watermark over everything a notification
    /// would show, so that it is never shown.
    pub async fn mark_chat_notified(&self, chat_id: ChatId) -> Result<()> {
        self.db()
            .with_write_transaction(async |txn| {
                let rebuild_set =
                    Chat::load_notification_rebuild_set(&mut *txn, chat_id, self.user_id()).await?;
                if let Some(newest) = rebuild_set.entries.last() {
                    Chat::set_notified_until(txn, chat_id, newest.timestamp()).await?;
                }
                Ok(())
            })
            .await
    }
}

pub struct ChatNotificationRebuild {
    pub rebuild_set: ChatNotificationRebuildSet,
    /// Distinct sender/reactor profiles referenced in `rebuild_set`
    pub participants: HashMap<UserId, UserProfile>,
    pub own_profile: UserProfile,
}
