// SPDX-FileCopyrightText: 2024 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

use std::time::Instant;

use aircommon::{
    credentials::{LeafCredential, UserCredential},
    crypto::indexed_aead::keys::UserProfileKey,
    identifiers::{MimiId, QualifiedGroupId, UserId},
    messages::{
        QueueMessage,
        client_as::EncryptedFriendshipPackage,
        client_ds::{
            AadMessage, AadPayload, ApqWelcomeBundle, DsCommitResponse, ExtractedQsQueueMessage,
            ExtractedQsQueueMessagePayload, QsQueueTargetedMessage, UserProfileKeyUpdateParams,
            WelcomeBundle,
        },
    },
    time::TimeStamp,
    utils::removed_client,
    virtual_client::KeyPackageBatchId,
};
use airprotos::client::{
    app_data::GroupAppData, component::GroupTombstone, group::GroupData,
    group_bootstrap::GroupBootstrapCarrier, self_group::SelfGroupAppMessage,
    virtual_client::extract_virtual_client_commit_data,
};
use anyhow::{Context, Result, bail, ensure};
use apqmls::messages::ApqMlsMessageIn;
use chrono::{DateTime, TimeDelta, Utc};
use mimi_content::{Disposition, MessageStatus, MessageStatusReport, MimiContent, NestedPart};
use mimi_room_policy::RoleIndex;
use openmls::{
    group::{GroupId, QueuedProposal},
    prelude::{
        ApplicationMessage, MlsMessageBodyIn, MlsMessageIn, ProcessedMessage,
        ProcessedMessageContent, ProtocolMessage, Sender, StagedCommit,
    },
};
use tls_codec::DeserializeBytes;
use tracing::{debug, error, info, warn};

use crate::{
    ChatAttributes, ChatMessage, ChatStatus, MediaType, Message, MimiContentExt, StoredRequest,
    SystemMessage,
    chats::{
        GroupDataExt, StatusRecord,
        messages::{
            edit::{MessageEdit, confirm_own_edit, handle_message_edit},
            persistence::apply_deleted_messages,
        },
        outgoing_requests, persistence,
        reactions::Reaction,
        request_expiry,
    },
    clients::{
        block_contact::{BlockedContact, BlockedContactError},
        own_client_info::{OwnClientInfo, UnlinkReason},
        process::process_as::{ConnectionInfoSource, OfferOutcome, TargetedMessageSource},
        targeted_message::TargetedMessageContent,
        update_key::{update_chat_attributes, update_chat_title},
        user_settings::ReadReceiptsSetting,
    },
    db::access::{WriteConnection, WriteDbTransaction},
    groups::{
        DecryptedProfileInfos, Group, JoinSigners, VerifiedGroup,
        client_auth_info::StorableUserCredential,
        pending_creation::PendingGroupCreation,
        process::{ProcessMessageProcessed, ProcessMessageResult},
    },
    job::{JobContext, JobContextDb, pending_chat_operation::PendingChatOperation},
    key_stores::{indexed_keys::StorableIndexedKey, queue_ratchets::StorableQsQueueRatchet},
    media_type,
    outbound_service::{
        account_deletion::AccountDeletion,
        chat_message_queue::ChatMessageQueue,
        resync::{Resync, ResyncStatus},
    },
    privacy_pass,
};

use super::{Chat, ChatId, CoreUser, TimestampedMessage, anyhow};

/// The outcome of processing a single QS message.
///
/// Folded into [`ProcessedQsMessages`].
#[derive(Default)]
pub struct QsMessageOutcome {
    new_chat: Option<NewChat>,
    new_connections: Vec<ChatId>,
    new_messages: Vec<ChatMessage>,
    updated_messages: Vec<ChatMessage>,
    reaction_notifications: Vec<ReactionNotification>,
    changed_chats: Vec<ChatId>,
    removed_chats: Vec<ChatId>,
    errors: Vec<anyhow::Error>,
}

impl QsMessageOutcome {
    pub(super) fn empty() -> QsMessageOutcome {
        Self::default()
    }

    fn dropped(error: impl Into<anyhow::Error>) -> QsMessageOutcome {
        Self {
            errors: vec![error.into()],
            ..Self::empty()
        }
    }

    fn new_chat(chat_id: ChatId, added_by: UserId, messages: Vec<ChatMessage>) -> QsMessageOutcome {
        Self {
            new_chat: Some(NewChat { chat_id, added_by }),
            new_messages: messages,
            ..Self::empty()
        }
    }

    pub(super) fn stale_chats(chat_ids: impl IntoIterator<Item = ChatId>) -> QsMessageOutcome {
        Self {
            removed_chats: chat_ids.into_iter().collect(),
            ..Self::empty()
        }
    }

    fn new_connection(stored: StoredRequest) -> QsMessageOutcome {
        Self {
            new_connections: vec![stored.chat_id],
            removed_chats: stored.moved_from.into_iter().collect(),
            ..Self::empty()
        }
    }

    fn messages(
        messages: Vec<ChatMessage>,
        reaction_notifications: Vec<ReactionNotification>,
        changed_chats: Vec<ChatId>,
    ) -> QsMessageOutcome {
        Self {
            new_messages: messages,
            reaction_notifications,
            changed_chats,
            ..Self::empty()
        }
    }
}

#[derive(Debug)]
pub struct NewChat {
    pub chat_id: ChatId,
    pub added_by: UserId,
}

#[derive(Debug, Default)]
pub struct ProcessedQsMessages {
    pub new_chats: Vec<NewChat>,
    pub new_messages: Vec<ChatMessage>,
    pub errors: Vec<anyhow::Error>,
    /// Number of messages, from the start of the batch, whose ratchet update
    /// was committed to the database. Includes dropped and replayed messages.
    pub processed: usize,
    pub new_connections: Vec<ChatId>,
    /// Reactions on our own messages, for which we should notify the user.
    pub reaction_notifications: Vec<ReactionNotification>,
    // Chats whose local notification content changed without necessarily producing a notification.
    //
    // For example, a message edit, remote delete, or a reaction retraction on one of our own
    // messages is such a change.
    pub chats_with_changed_notifications: Vec<ChatId>,
    /// Chats whose notifications are stale, because a newer contact request
    /// moved them, here or on another device of the user, or because another
    /// device of the user accepted their requests.
    pub removed_chats: Vec<ChatId>,
}

/// A reaction by another user on a message we sent.
///
/// Only reactions on our own messages produce these (and only additions, not
/// retractions); the consumer turns them into user-facing notifications.
#[derive(Debug, Clone)]
pub struct ReactionNotification {
    pub chat_id: ChatId,
    pub reactor: UserId,
    pub emoji: String,
    pub created_at: DateTime<Utc>,
    pub original_chat_message: ChatMessage,
}

impl ProcessedQsMessages {
    pub fn is_empty(&self) -> bool {
        self.new_chats.is_empty()
            && self.new_messages.is_empty()
            && self.errors.is_empty()
            && self.new_connections.is_empty()
            && self.reaction_notifications.is_empty()
            && self.chats_with_changed_notifications.is_empty()
            && self.removed_chats.is_empty()
    }

    fn merge(
        &mut self,
        QsMessageOutcome {
            new_chat,
            new_connections,
            new_messages,
            updated_messages,
            reaction_notifications,
            changed_chats,
            removed_chats,
            errors,
        }: QsMessageOutcome,
    ) {
        for updated in updated_messages {
            for reaction in &mut self.reaction_notifications {
                if reaction.original_chat_message.id() == updated.id() {
                    reaction.original_chat_message = updated.clone();
                }
            }
            let Some(index) =
                (self.new_messages.iter()).position(|message| message.id() == updated.id())
            else {
                continue;
            };
            if updated.message().is_deleted() {
                self.new_messages.remove(index);
            } else {
                self.new_messages[index] = updated;
            }
        }
        self.new_chats.extend(new_chat);
        self.new_connections.extend(new_connections);
        self.new_messages.extend(new_messages);
        self.reaction_notifications.extend(reaction_notifications);
        self.chats_with_changed_notifications.extend(changed_chats);
        self.removed_chats.extend(removed_chats);
        self.errors.extend(errors);
    }
}

/// Messages produced by handling a single QS message.
#[derive(Default)]
struct HandledMessages {
    new_messages: Vec<TimestampedMessage>,
    updated_messages: Vec<ChatMessage>,
    reaction_notifications: Vec<ReactionNotification>,
    changed_chats: Vec<ChatId>,
}

impl CoreUser {
    /// Process a decrypted message received from the QS queue.
    ///
    /// Returns the [`ChatId`] of newly created chats and any
    /// [`ChatMessage`]s produced by processin the QS message.
    ///
    /// TODO: This function is (still) async, because depending on the message
    /// it processes, it might do one of the following:
    ///
    /// * fetch credentials from the AS to authenticate existing group members
    ///   (when joining a new group) or new group members (when processing an
    ///   Add or external join)
    /// * download AddInfos (KeyPackages, etc.) from the DS. This happens when a
    ///   user externally joins a connection group and the contact is upgraded
    ///   from partial contact to full contact.
    /// * get a QS verifying key from the QS. This also happens when a user
    ///   externally joins a connection group to verify the KeyPackageBatches
    ///   received from the QS as part of the AddInfo download.
    async fn process_qs_message<'a>(
        &'a self,
        txn: &'a mut WriteDbTransaction<'_>,
        qs_queue_message: ExtractedQsQueueMessage,
        read_receipts_enabled: bool,
    ) -> Result<QsMessageOutcome> {
        // TODO: We should verify whether the messages are valid messages, i.e.
        // if it doesn't mix requests, etc. I think the DS already does some of this
        // and we might be able to re-use code.

        let started = Instant::now();

        // Keep track of freshly joined groups s.t. we can later update our user auth keys.
        let ds_timestamp = qs_queue_message.timestamp;
        let res = match qs_queue_message.payload {
            ExtractedQsQueueMessagePayload::WelcomeBundle(welcome_bundle) => {
                Box::pin(self.handle_welcome_bundle(txn, welcome_bundle, ds_timestamp)).await
            }
            ExtractedQsQueueMessagePayload::ApqWelcomeBundle(welcome_bundle) => {
                self.handle_apq_welcome_bundle(txn, welcome_bundle, ds_timestamp)
                    .await
            }
            ExtractedQsQueueMessagePayload::MlsMessage(mls_message) => {
                Box::pin(self.handle_mls_message(
                    txn,
                    *mls_message,
                    ds_timestamp,
                    read_receipts_enabled,
                ))
                .await
            }
            ExtractedQsQueueMessagePayload::ApqMlsMessage(apq_mls_message) => {
                Box::pin(self.handle_apq_mls_message(
                    txn,
                    *apq_mls_message,
                    ds_timestamp,
                    read_receipts_enabled,
                ))
                .await
            }
            ExtractedQsQueueMessagePayload::UserProfileKeyUpdate(
                user_profile_key_update_params,
            ) => self
                .handle_user_profile_key_update(txn, user_profile_key_update_params)
                .await
                .map(|_| QsMessageOutcome::empty()),
            ExtractedQsQueueMessagePayload::TargetedMessage(
                QsQueueTargetedMessage::ApplicationMessage(mls_message_bytes),
            ) => {
                let mls_message = MlsMessageIn::tls_deserialize_exact_bytes(&mls_message_bytes)
                    .context("Failed to deserialize targeted MLS message")?;
                Box::pin(self.handle_targeted_application_message(txn, mls_message, ds_timestamp))
                    .await
            }
            ExtractedQsQueueMessagePayload::DsCommitResponse(ds_commit_response) => self
                .handle_commit_response(txn, ds_commit_response)
                .await
                .map(|_| QsMessageOutcome::empty()),
            ExtractedQsQueueMessagePayload::GroupCreationEcho(echo) => {
                Box::pin(self.handle_group_bootstrap_echo(
                    txn,
                    echo,
                    GroupBootstrapCarrier::CreationEcho,
                    ds_timestamp,
                ))
                .await
            }
            ExtractedQsQueueMessagePayload::GroupJoinEcho(echo) => {
                Box::pin(self.handle_group_bootstrap_echo(
                    txn,
                    echo,
                    GroupBootstrapCarrier::JoinEcho,
                    ds_timestamp,
                ))
                .await
            }
        };

        debug!(elapsed = ?started.elapsed(), "Processed QS message");
        res
    }

    async fn handle_commit_response(
        &self,
        txn: &mut WriteDbTransaction<'_>,
        commit_response: DsCommitResponse,
    ) -> anyhow::Result<()> {
        let DsCommitResponse {
            group_id,
            epoch,
            timestamp,
            key_package_batch,
        } = commit_response;

        // Load the group by group_id
        let Some(mut group) = Group::load_verified(&mut *txn, &group_id).await? else {
            // A commit of ours that was still queued when we left
            if let Some(chat) = Chat::load_by_group_id(&mut *txn, &group_id).await?
                && let ChatStatus::Inactive(_) = chat.status()
            {
                return Ok(());
            }
            bail!("Can't find group for commit response");
        };

        // Check how the message epoch compares to our group's local epoch.
        if group.mls_group().epoch() < epoch {
            error!(
                local_epoch=?group.mls_group().epoch(),
                confirmation_epoch=?epoch,
                "Received commit response for future epoch",
            );
            bail!("Received commit response for future epoch");
        } else if group.mls_group().epoch() > epoch {
            // It's just a confirmation for an old commit we already merged.
            return Ok(());
        }

        // If yes, merge the commit and store the updated group
        let (mut group_messages, group_data) =
            group.merge_pending_commit(txn, None, timestamp).await?;
        group
            .group_mut()
            .store_update(&mut *txn, Some(timestamp), None)
            .await?;

        let mut chat = Chat::load_by_group_id(&mut *txn, &group_id)
            .await?
            .context("Can't find chat for commit response")?;

        let pq_updated_at = group.is_apq().then_some(timestamp);
        group
            .group_mut()
            .store_update(&mut *txn, Some(timestamp), pq_updated_at)
            .await?;

        self.finalize_own_commit(
            txn,
            &group,
            &mut chat,
            group_data,
            &mut group_messages,
            key_package_batch,
            timestamp,
        )
        .await?;

        CoreUser::store_new_messages(&mut *txn, chat.id(), group_messages).await?;

        Ok(())
    }

    /// Applies the side effects of merging one of our own commits: any group
    /// data change carried by the commit (chat title and picture) is applied
    /// to `chat`, appending the corresponding system messages to
    /// `group_messages`, and the pending chat operation is deleted.
    ///
    /// Shared by the `DsCommitResponse` and `OwnPendingCommit` paths, which
    /// race to merge our own commit: the DS both responds directly and echoes
    /// the commit back via fanout, so whichever arrives first must run these
    /// side effects (the loser bails early on the now-stale epoch). The caller
    /// is responsible for storing `group_messages`.
    #[expect(clippy::too_many_arguments)]
    async fn finalize_own_commit(
        &self,
        txn: &mut WriteDbTransaction<'_>,
        group: &Group,
        chat: &mut Chat,
        group_data: Option<GroupData>,
        group_messages: &mut Vec<TimestampedMessage>,
        key_package_batch: Option<KeyPackageBatchId>,
        ds_timestamp: TimeStamp,
    ) -> anyhow::Result<()> {
        // Update group data in chat attributes if present. The picture is not
        // part of the commit, it is stored with the pending update.
        if let Some(group_data) = group_data
            && let (title, _profile) = group_data.into_parts(group.identity_link_wrapper_key())
            && let Some(title) = title
        {
            match PendingChatOperation::load_new_chat_picture(&mut *txn, group.group_id()).await? {
                Some(picture) => {
                    let attributes = ChatAttributes::new(title, picture);
                    update_chat_attributes(
                        txn,
                        chat,
                        self.user_id(),
                        attributes,
                        ds_timestamp,
                        group_messages,
                    )
                    .await?;
                }
                None => {
                    update_chat_title(
                        &mut *txn,
                        chat,
                        self.user_id(),
                        title,
                        ds_timestamp,
                        group_messages,
                    )
                    .await?;
                }
            }
        }

        // Our self-group commit was accepted: complete the pending intent it
        // asserted before the operation is deleted. Only self-group commits
        // carry settings or token seeds.
        if group.is_self_group() {
            PendingChatOperation::complete_self_group_intent_of_group(&mut *txn, group.group_id())
                .await?;
        }

        // Complete the pending chat operation
        PendingChatOperation::complete_own_commit(
            txn,
            group.group_id(),
            key_package_batch.as_ref(),
        )
        .await?;

        Ok(())
    }

    async fn handle_welcome_bundle(
        &self,
        txn: &mut WriteDbTransaction<'_>,
        welcome_bundle: WelcomeBundle,
        ds_timestamp: TimeStamp,
    ) -> Result<QsMessageOutcome> {
        // WelcomeBundle Phase 1: Join the group. This might involve loading AS credentials or
        // fetching them from the AS.
        let (group, sender_user_id, member_profile_info) = Box::pin(Group::join_group(
            welcome_bundle,
            &self.inner.key_store.wai_ear_key,
            &mut *txn,
            &self.inner.api_clients,
            self.signing_key(),
        ))
        .await?;
        self.finalize_welcome(
            txn,
            ds_timestamp,
            group,
            sender_user_id,
            member_profile_info,
        )
        .await
    }

    async fn handle_apq_welcome_bundle(
        &self,
        txn: &mut WriteDbTransaction<'_>,
        welcome_bundle: ApqWelcomeBundle,
        ds_timestamp: TimeStamp,
    ) -> anyhow::Result<QsMessageOutcome> {
        // WelcomeBundle Phase 1: Join the group. This might involve loading AS credentials or
        // fetching them from the AS.
        let own_client_info = OwnClientInfo::load(&mut *txn).await?;
        let signers = JoinSigners {
            client: self.signing_key(),
            self_group: own_client_info.self_group_signing_key.as_ref(),
        };
        let (group, sender_user_id, member_profile_info) = Box::pin(Group::join_apq_group(
            welcome_bundle,
            &self.inner.key_store.wai_ear_key,
            txn,
            &self.inner.api_clients,
            signers,
        ))
        .await?;

        let group_id = group.group_id();
        if own_client_info.self_group_id.as_ref() == Some(group_id) {
            debug!("joined self group as a linked device");
            let self_chat_id = match ChatId::load_from_group_id(&mut *txn, group_id).await? {
                Some(chat_id) => chat_id,
                None => self.create_self_chat(&mut *txn, group_id.clone()).await?,
            };
            // The self chat's system message is not news, so it is not
            // reported where it could raise a notification.
            return Ok(QsMessageOutcome::new_chat(
                self_chat_id,
                sender_user_id,
                Vec::new(),
            ));
        }

        self.finalize_welcome(
            txn,
            ds_timestamp,
            group,
            sender_user_id,
            member_profile_info,
        )
        .await
    }

    async fn finalize_welcome(
        &self,
        txn: &mut WriteDbTransaction<'_>,
        ds_timestamp: TimeStamp,
        group: Group,
        sender_user_id: UserId,
        member_profile_info: DecryptedProfileInfos,
    ) -> anyhow::Result<QsMessageOutcome> {
        let group_id = group.group_id().clone();

        // WelcomeBundle Phase 2: Fetch the user profiles of the group members
        // and decrypt them.

        // TODO: This can fail in some cases. If it does, we should fetch and
        // process messages and then try again.
        for profile_info in member_profile_info.members {
            Self::schedule_fetch_user_profile(&mut *txn, profile_info).await?;
        }

        // WelcomeBundle Phase 3: Store the user profiles of the group
        // members if they don't exist yet and store the group and the
        // new chat.

        let attributes =
            Self::chat_attributes_from_group_data(txn, &group, &sender_user_id, ds_timestamp)
                .await?;

        let mut chat = Chat::new_group_chat(group_id.clone(), attributes);
        // Keeps the "added you" message unread, so the chat is not empty
        // unless another device read it
        chat.last_read = ds_timestamp
            .checked_sub_signed(TimeDelta::milliseconds(1))
            .unwrap_or(*ds_timestamp);
        let own_profile_key = UserProfileKey::load_own(&mut *txn).await?;
        // If we've been in that chat before, we delete the old chat
        // first and then create a new one. We do leave the messages
        // intact, though.
        chat.store(&mut *txn).await?;

        // Add system message who added us to the group.
        // TODO(gabriel): here, we could inform _other_ users that a new client has been linked.
        let system_message = ChatMessage::new_system_message(
            chat.id(),
            ds_timestamp,
            SystemMessage::Add(Some(sender_user_id.clone()), self.user_id().clone()),
        );
        system_message.store(&mut *txn).await?;
        let messages = vec![system_message];

        // WelcomeBundle Phase 4: Check whether our user profile key is up to
        // date and if not, update it.
        if member_profile_info.own_profile_key.as_ref() != Some(&own_profile_key) {
            let qualified_group_id = QualifiedGroupId::try_from(group.group_id().clone())?;
            let api_client = self
                .inner
                .api_clients
                .get(qualified_group_id.owning_domain())?;
            let encrypted_profile_key =
                own_profile_key.encrypt(group.identity_link_wrapper_key(), self.user_id())?;
            let params = UserProfileKeyUpdateParams {
                group_id: group.group_id().clone(),
                sender_index: group.own_index(),
                user_profile_key: encrypted_profile_key,
            };
            api_client
                .ds_user_profile_key_update(params, self.signing_key(), group.group_state_ear_key())
                .await?;
        }

        Ok(QsMessageOutcome::new_chat(
            chat.id(),
            sender_user_id,
            messages,
        ))
    }

    /// Decodes the group data extension into the attributes of the chat a
    /// joiner creates for `group`.
    ///
    /// An external group profile is not yet available, so it is scheduled for
    /// a fetch and the picture stays empty until it arrives.
    pub(crate) async fn chat_attributes_from_group_data(
        txn: &mut WriteDbTransaction<'_>,
        group: &Group,
        sender_id: &UserId,
        ds_timestamp: TimeStamp,
    ) -> anyhow::Result<ChatAttributes> {
        let group_data = group.group_data()?.context("No group data")?;
        let (title, external_group_profile) =
            group_data.into_parts(group.identity_link_wrapper_key());
        let title = title.context("No group title")?;
        if let Some(external_group_profile) = external_group_profile {
            Self::schedule_fetch_group_profile(
                &mut *txn,
                group.group_id().clone(),
                sender_id.clone(),
                ds_timestamp,
                external_group_profile,
                true,
            )
            .await?;
        }
        Ok(ChatAttributes {
            title,
            picture: None,
        })
    }

    /// Loads the chat and the verified group for the given group id.
    /// Returns `None` for a chat we left: its group is deleted, but the queue
    /// still delivers for it until another member commits our removal.
    async fn load_chat_and_group(
        txn: &mut WriteDbTransaction<'_>,
        group_id: &GroupId,
    ) -> Result<Option<(Chat, VerifiedGroup)>> {
        let chat = Chat::load_by_group_id(&mut *txn, group_id)
            .await?
            .ok_or_else(|| anyhow!("No chat found for group ID {group_id:?}"))?;
        let Some(group) = Group::load_verified(&mut *txn, group_id).await? else {
            if let ChatStatus::Inactive(_) = chat.status() {
                debug!(chat_id = %chat.id(), "Dropping message for a group we left");
                return Ok(None);
            }
            bail!("No group found for group ID {group_id:?}");
        };
        Ok(Some((chat, group)))
    }

    /// Unwraps the result of processing an MLS message.
    ///
    /// Returns `None` if the message was ignored or requires a resync, in which case the pending
    /// commit is marked as failed.
    async fn take_processed(
        txn: &mut WriteDbTransaction<'_>,
        chat_id: ChatId,
        group: &mut VerifiedGroup,
        result: ProcessMessageResult,
    ) -> Result<Option<ProcessMessageProcessed>> {
        match result {
            ProcessMessageResult::Processed(processed) => Ok(Some(*processed)),
            ProcessMessageResult::Ignored => Ok(None),
            ProcessMessageResult::ResyncRequired(reason) => {
                let group_id = group.group_id().clone();
                match Resync::status(&mut *txn, &group_id).await? {
                    None => {
                        warn!(
                            %chat_id, ?group_id, %reason,
                            "Group is out of sync; scheduling resync"
                        );
                        Resync::for_group(chat_id, group.group(), reason)
                            .enqueue(&mut *txn)
                            .await?;
                        group.group_mut().mark_commit_failed(&mut *txn).await?;
                    }
                    Some(ResyncStatus::Pending) => {
                        debug!(
                            %chat_id, ?group_id, %reason,
                            "Group is out of sync; resync already scheduled"
                        );
                    }
                    Some(ResyncStatus::Failed) => {
                        warn!(
                            %chat_id, ?group_id, %reason,
                            "Group is out of sync; earlier resync failed permanently, not scheduling"
                        );
                    }
                }
                Ok(None)
            }
        }
    }

    async fn handle_targeted_application_message<'a>(
        &'a self,
        txn: &'a mut WriteDbTransaction<'_>,
        mls_message: MlsMessageIn,
        ds_timestamp: TimeStamp,
    ) -> Result<QsMessageOutcome> {
        let MlsMessageBodyIn::PrivateMessage(app_msg) = mls_message.extract() else {
            bail!("Unexpected message type")
        };
        let protocol_message = ProtocolMessage::from(app_msg);

        // MLSMessage Phase 1: Load the chat and the group.
        let group_id = protocol_message.group_id().clone();
        let Some((chat, mut group)) = Self::load_chat_and_group(txn, &group_id).await? else {
            return Ok(QsMessageOutcome::empty());
        };

        // MLSMessage Phase 2: Process the message
        let result = group
            .group_mut()
            .process_message(
                &mut *txn,
                &self.inner.api_clients,
                self.signing_key().credential(),
                protocol_message,
            )
            .await?;
        let Some(ProcessMessageProcessed {
            processed_message, ..
        }) = Self::take_processed(txn, chat.id(), &mut group, result).await?
        else {
            return Ok(QsMessageOutcome::empty());
        };

        let Sender::Member(sender_index) = processed_message.sender() else {
            bail!("Sender is not a member");
        };
        let sender_user_credential = group
            .credential_at(*sender_index)?
            .context("No sender user credential found")?;

        let ProcessedMessageContent::ApplicationMessage(application_message) =
            processed_message.into_content()
        else {
            bail!("Only application messages are expected in targeted messages");
        };

        let TargetedMessageContent::ConnectionRequest(connection_info) =
            TargetedMessageContent::tls_deserialize_exact_bytes(&application_message.into_bytes())?;

        // Extract connection info source from the targeted message
        let connection_info_source =
            ConnectionInfoSource::TargetedMessage(Box::new(TargetedMessageSource {
                connection_info,
                sender_user_credential,
                origin_chat_id: chat.id(),
                sent_at: ds_timestamp,
            }));

        let mut context = JobContext {
            api_clients: &self.inner.api_clients,
            http_client: &self.inner.http_client,
            db: JobContextDb::Transaction(txn),
            key_store: &self.inner.key_store,
            now: Utc::now(),
            qs_client_id: &self.inner.qs_client_id,
        };

        let outcome =
            CoreUser::process_connection_offer(&mut context, connection_info_source).await?;
        match outcome {
            OfferOutcome::Stored(stored) => Ok(QsMessageOutcome::new_connection(stored)),
            OfferOutcome::Closing | OfferOutcome::Dropped => Ok(QsMessageOutcome::empty()),
        }
    }

    async fn handle_mls_message(
        &self,
        txn: &mut WriteDbTransaction<'_>,
        mls_message: MlsMessageIn,
        ds_timestamp: TimeStamp,
        read_receipts_enabled: bool,
    ) -> Result<QsMessageOutcome> {
        let protocol_message: ProtocolMessage = match mls_message.extract() {
            MlsMessageBodyIn::PublicMessage(handshake_message) =>
                handshake_message.into(),
            // Only application messages are private
            MlsMessageBodyIn::PrivateMessage(app_msg) => app_msg.into(),
            // Welcomes always come as a WelcomeBundle, not as an MLSMessage.
            MlsMessageBodyIn::Welcome(_) |
            // Neither GroupInfos nor KeyPackages should come from the queue.
            MlsMessageBodyIn::GroupInfo(_) | MlsMessageBodyIn::KeyPackage(_) => bail!("Unexpected message type"),
        };
        if let Some(outcome) =
            Self::handle_join_before_onboarding(txn, &protocol_message, ds_timestamp).await?
        {
            return Ok(outcome);
        }

        // MLSMessage Phase 1: Load the chat and the group.
        //
        // The group is loaded regardless of whether it has a pending commit or
        // not.
        let group_id = protocol_message.group_id().clone();
        let Some((chat, mut group)) = Self::load_chat_and_group(txn, &group_id).await? else {
            return Ok(QsMessageOutcome::empty());
        };

        // MLSMessage Phase 2: Process the message
        let result = group
            .group_mut()
            .process_message(
                &mut *txn,
                &self.inner.api_clients,
                self.signing_key().credential(),
                protocol_message,
            )
            .await?;
        let Some(processed_message) =
            Self::take_processed(txn, chat.id(), &mut group, result).await?
        else {
            return Ok(QsMessageOutcome::empty());
        };

        Box::pin(self.finalize_handle_message(
            txn,
            ds_timestamp,
            read_receipts_enabled,
            chat,
            group,
            processed_message,
        ))
        .await
    }

    /// Test-only: drive an incoming MLS message (e.g. the DS echo of our own
    /// commit) through the same processing path the QS queue uses, so tests can
    /// exercise the `OwnPendingCommit` merge without a live server.
    #[cfg(any(test, feature = "test_utils"))]
    pub async fn process_incoming_mls_message(
        &self,
        mls_message_bytes: &[u8],
    ) -> Result<QsMessageOutcome> {
        let mls_message = MlsMessageIn::tls_deserialize_exact_bytes(mls_message_bytes)?;
        let ds_timestamp = TimeStamp::now();
        self.db()
            .with_write_transaction(async |txn| {
                Box::pin(self.handle_mls_message(txn, mls_message, ds_timestamp, false)).await
            })
            .await
    }

    /// Test-only: the APQ variant of [`Self::process_incoming_mls_message`].
    #[cfg(any(test, feature = "test_utils"))]
    pub async fn process_incoming_apq_mls_message(
        &self,
        apq_mls_message_bytes: &[u8],
    ) -> Result<QsMessageOutcome> {
        let apq_mls_message = ApqMlsMessageIn::tls_deserialize_exact_bytes(apq_mls_message_bytes)?;
        let ds_timestamp = TimeStamp::now();
        self.db()
            .with_write_transaction(async |txn| {
                Box::pin(self.handle_apq_mls_message(txn, apq_mls_message, ds_timestamp, false))
                    .await
            })
            .await
    }

    async fn handle_apq_mls_message(
        &self,
        txn: &mut WriteDbTransaction<'_>,
        apq_mls_message: ApqMlsMessageIn,
        ds_timestamp: TimeStamp,
        read_receipts_enabled: bool,
    ) -> anyhow::Result<QsMessageOutcome> {
        let protocol_message = apq_mls_message
            .into_protocol_message()
            .context("expected APQMLS protocol message")?;

        let t_message = protocol_message.t_protocol_message();
        if let Some(outcome) =
            Self::handle_join_before_onboarding(txn, t_message, ds_timestamp).await?
        {
            return Ok(outcome);
        }

        // MLSMessage Phase 1: Load the chat and the group.
        //
        // The group is loaded regardless of whether it has a pending commit or
        // not.
        let group_id = protocol_message.group_id().t_group_id().clone();
        let Some((chat, mut group)) = Self::load_chat_and_group(txn, &group_id).await? else {
            return Ok(QsMessageOutcome::empty());
        };

        // MLSMessage Phase 2: Process the message
        let result = group
            .group_mut()
            .process_apq_message(
                txn,
                self.api_clients(),
                self.signing_key().credential(),
                protocol_message,
            )
            .await?;
        let Some(processed_message) =
            Self::take_processed(txn, chat.id(), &mut group, result).await?
        else {
            return Ok(QsMessageOutcome::empty());
        };

        Box::pin(self.finalize_handle_message(
            txn,
            ds_timestamp,
            read_receipts_enabled,
            chat,
            group,
            processed_message,
        ))
        .await
    }

    async fn finalize_handle_message(
        &self,
        txn: &mut WriteDbTransaction<'_>,
        ds_timestamp: TimeStamp,
        read_receipts_enabled: bool,
        mut chat: Chat,
        mut group: VerifiedGroup,
        processed_message: ProcessMessageProcessed,
    ) -> anyhow::Result<QsMessageOutcome> {
        let ProcessMessageProcessed {
            processed_message,
            we_were_removed,
            profile_infos,
            connection_request_effects,
        } = processed_message;

        let sender = processed_message.sender().clone();
        let sender_user_id = LeafCredential::from_credential(processed_message.credential())?
            .user_id(group.own_user_id())
            .clone();

        let aad = processed_message.tail_aad().to_vec();
        let key_package_batch = own_commit_key_package_batch(&processed_message)?;

        let chat_id = chat.id();

        // While a leave is still retried, the group is kept and the queue
        // delivers its messages. Drop them, but keep the MLS state in sync.
        let left_group =
            chat.chat_type().is_group() && matches!(chat.status(), ChatStatus::Inactive(_));

        let HandledMessages {
            new_messages,
            updated_messages,
            reaction_notifications,
            mut changed_chats,
        } = match processed_message.into_content() {
            ProcessedMessageContent::ApplicationMessage(_) if left_group => {
                debug!("Dropping application message in a group we left");
                HandledMessages::default()
            }
            ProcessedMessageContent::ApplicationMessage(application_message) => {
                // Drop messages in 1:1 blocked chats Note: In group chats, messages
                // from blocked users are still received and processed.
                if chat.status() == &ChatStatus::Blocked {
                    bail!(BlockedContactError);
                }
                self.handle_application_message(
                    &mut *txn,
                    &group,
                    application_message,
                    ds_timestamp,
                    &sender_user_id,
                    read_receipts_enabled,
                )
                .await?
            }
            ProcessedMessageContent::ProposalMessage(proposal) => {
                let new_messages = self
                    .handle_proposal_message(&mut *txn, &mut group, *proposal, ds_timestamp)
                    .await?;
                group
                    .group_mut()
                    .store_update(&mut *txn, None, None)
                    .await?;
                HandledMessages {
                    new_messages: if left_group { Vec::new() } else { new_messages },
                    ..Default::default()
                }
            }
            ProcessedMessageContent::StagedCommitMessage(staged_commit) => {
                // Only our own devices are members of an unconfirmed connection
                // group, besides a recipient that closes it right after its
                // join. Its deletion ends the request, see
                // `end_outgoing_request`.
                let ended = we_were_removed && chat.is_unconfirmed();
                let tombstone = GroupAppData::tombstone(staged_commit.group_context().extensions());
                let sender_user_credential =
                    StorableUserCredential::load_by_user_id(&mut *txn, &sender_user_id)
                        .await?
                        .ok_or_else(|| anyhow!("No sender user credential found"))?
                        .into();
                let new_messages = self
                    .handle_staged_commit_message(
                        &mut *txn,
                        &mut group,
                        chat,
                        *staged_commit,
                        aad,
                        ds_timestamp,
                        &sender,
                        &sender_user_credential,
                        we_were_removed,
                    )
                    .await?;
                group
                    .group_mut()
                    .store_update(&mut *txn, None, None)
                    .await?;
                log_processed_commit(&group, &sender);

                if ended {
                    if let Some(mut chat) = Chat::load(&mut *txn, &chat_id).await? {
                        Self::end_outgoing_request(
                            txn,
                            &mut chat,
                            tombstone.as_ref(),
                            &sender_user_id,
                            ds_timestamp,
                        )
                        .await?;
                    }
                    return Ok(QsMessageOutcome::empty());
                }
                HandledMessages {
                    new_messages: if left_group { Vec::new() } else { new_messages },
                    ..Default::default()
                }
            }
            ProcessedMessageContent::ExternalJoinProposalMessage(_) => {
                bail!("Unexpected ExternalJoinProposalMessage, should have been rejected before")
            }
            ProcessedMessageContent::OwnPendingCommit => {
                // Our own commit was echoed back before the matching
                // `DsCommitResponse` arrived, so we merge it here and run
                // the same side effects the response would have.
                let (mut group_messages, group_data) = group
                    .merge_pending_commit(&mut *txn, None, ds_timestamp)
                    .await?;
                let pq_updated_at = group.is_apq().then_some(ds_timestamp);
                group
                    .group_mut()
                    .store_update(&mut *txn, Some(ds_timestamp), pq_updated_at)
                    .await?;
                log_processed_commit(&group, &sender);
                self.finalize_own_commit(
                    &mut *txn,
                    &group,
                    &mut chat,
                    group_data,
                    &mut group_messages,
                    key_package_batch,
                    ds_timestamp,
                )
                .await?;
                // As on a sibling, deleting an unconfirmed connection group
                // ends the request, which the chat records itself.
                if chat.is_unconfirmed()
                    && let AadPayload::DeleteGroup =
                        AadMessage::tls_deserialize_exact_bytes(&aad)?.into_payload()
                {
                    group_messages.clear();
                }
                HandledMessages {
                    new_messages: group_messages,
                    ..Default::default()
                }
            }
            ProcessedMessageContent::OwnPrivateMessage => {
                bail!("Unexpected OwnPrivateMessage, should have been ignored");
            }
            ProcessedMessageContent::UnresolvedAppDataCommit(_) => {
                bail!("Unexpected UnresolvedAppDataCommit, should have been resolved before")
            }
        };

        let messages = Self::store_new_messages(&mut *txn, chat_id, new_messages).await?;

        // A message we sent from another device is read by definition. The send
        // path does this locally (see `store_group_update`) already.
        if let Some(own_message) = messages
            .iter()
            .filter(|message| message.message().sender() == Some(self.user_id()))
            .max_by_key(|message| message.timestamp())
        {
            Chat::mark_as_read_until_message_id(
                &mut *txn,
                chat_id,
                own_message.id(),
                self.user_id(),
            )
            .await?;
        }

        // Edits and remote deletes only rebuild the chat notification silently, they must not be
        // returned as new messages, which would alert like a new message.
        for updated_message in &updated_messages {
            changed_chats.push(updated_message.chat_id());
            updated_message.update(&mut *txn).await?;
            updated_message.replace_mentions(&mut *txn).await?;
        }

        // Schedule delivery receipts for incoming new and updated messages.
        // Messages of the own user are skipped: they are echoes of another
        // device of ours, and a receipt for them would mark our own message as
        // delivered. Deletions are skipped as well: there is nothing left to
        // report on, and the report would overwrite the sender's deleted row.
        let delivery_receipts = messages
            .iter()
            .chain(&updated_messages)
            .filter_map(|message| {
                if let Message::Content(content_message) = message.message()
                    && content_message.sender() != self.user_id()
                    && !message.message().is_deleted()
                    && let Disposition::Render | Disposition::Attachment =
                        content_message.content().nested_part.disposition()
                    && let Some(mimi_id) = content_message.mimi_id()
                {
                    Some((message.id(), mimi_id, MessageStatus::Delivered))
                } else {
                    None
                }
            });

        self.outbound_service()
            .schedule_receipts(&mut *txn, chat_id, delivery_receipts)
            .await?;

        // MLSMessage Phase 4: Fetch user profiles of new clients and store them.
        for profile_info in profile_infos {
            Self::schedule_fetch_user_profile(&mut *txn, profile_info).await?;
        }

        let mut outcome =
            QsMessageOutcome::messages(messages, reaction_notifications, changed_chats);
        outcome.updated_messages = updated_messages;
        outcome.new_connections = connection_request_effects.new_requests;
        outcome.removed_chats = connection_request_effects.stale_chats;
        Ok(outcome)
    }

    /// Returns a message if it should be stored, otherwise an empty vec.
    async fn handle_application_message(
        &self,
        txn: &mut WriteDbTransaction<'_>,
        group: &Group,
        application_message: ApplicationMessage,
        ds_timestamp: TimeStamp,
        sender: &UserId,
        read_receipts_enabled: bool,
    ) -> anyhow::Result<HandledMessages> {
        let mut content = MimiContent::deserialize(&application_message.into_bytes());

        // Application messages in the self group with extensions
        if group.is_self_group()
            && sender == self.user_id()
            && let Ok(content) = &content
            && let Some(message) = content.self_group_message()
        {
            let changed_chats = self
                .handle_self_group_app_message(txn, message, ds_timestamp)
                .await?;
            return Ok(HandledMessages {
                changed_chats,
                ..Default::default()
            });
        }

        // Delivery receipt
        if let Ok(content) = &content
            && let NestedPart::SinglePart {
                content_type,
                content: report_content,
                ..
            } = &content.nested_part
            && MediaType::of(content_type) == media_type::MESSAGE_STATUS
        {
            let mut report = MessageStatusReport::deserialize(report_content)?;

            // A report from one of our own clients is a sibling's read marker,
            // not a receipt from someone else. The setting governs what we tell
            // others, so it must not silence what our own devices tell us.
            let is_own_report = sender == self.user_id();
            if !read_receipts_enabled && !is_own_report {
                // A read implies delivery, and the sender may have skipped the
                // delivery receipt in favor of the read one.
                for status in &mut report.statuses {
                    if status.status == MessageStatus::Read {
                        status.status = MessageStatus::Delivered;
                    }
                }
            }

            let record = StatusRecord::borrowed(sender, report, ds_timestamp);
            record.store_report(txn).await?;
            let changed_chats = if is_own_report {
                record.advance_read_markers(txn, self.user_id()).await?
            } else {
                Vec::new()
            };

            // Delivery receipt messages are not stored
            return Ok(HandledMessages {
                changed_chats,
                ..Default::default()
            });
        }

        // Reaction (add or retraction).
        //
        // Must come before the message-edit branch: a retraction carries
        // `replaces` and would otherwise be misrouted as an edit.
        if let Ok(content) = &content
            && matches!(
                &content.nested_part,
                NestedPart::SinglePart {
                    disposition: Disposition::Reaction,
                    ..
                }
            )
        {
            // Don't fail here, otherwise message processing of other messages will fail.
            let mut savepoint_txn = txn.begin().await?;
            let handled = self
                .handle_reaction(&mut savepoint_txn, group, content, sender, ds_timestamp)
                .await
                .inspect_err(|error| {
                    warn!(%error, "Cannot apply reaction; skipping");
                })
                .ok();
            let (notification, changed_chat) = match handled {
                Some(handled) => {
                    savepoint_txn.commit().await?;
                    handled
                }
                None => (None, None),
            };

            // Reactions are not stored as messages; the targeted message is
            // notified as updated from within the handler.
            return Ok(HandledMessages {
                reaction_notifications: notification.into_iter().collect(),
                changed_chats: changed_chat.into_iter().collect(),
                ..Default::default()
            });
        }

        // A message we already store is an echo or a replay and must not be
        // stored again. This must run before the edit branch, otherwise a
        // replayed edit is applied a second time and prematurely lands in the
        // edit history, blocking later edits of the same message.
        if let Ok(content) = &content
            && Box::pin(self.reconcile_known_message(txn, group, content, sender, ds_timestamp))
                .await?
        {
            return Ok(Default::default());
        }

        // Message edit
        if let Ok(content) = &mut content
            && let Some(mimi_id) = content.replaces.map(MimiId::from)
        {
            // Don't fail here, otherwise message processing of other messages will fail.
            let mut savepoint_txn = txn.begin().await?;
            let message = handle_message_edit(
                &mut savepoint_txn,
                group.group_id(),
                group.members(),
                ds_timestamp,
                sender,
                mimi_id,
                std::mem::take(content),
                self.user_id(),
            )
            .await
            .inspect_err(|error| {
                // The edit cannot be applied, so we skip it. This happens if
                // the original message was deleted, if it was sent before we
                // joined the group, or if the edit exceeds the edit limits.
                warn!(%error, "Cannot apply message edit; skipping");
            })
            .ok();
            if message.is_some() {
                savepoint_txn.commit().await?;
            }

            return Ok(HandledMessages {
                updated_messages: message.into_iter().collect(),
                ..Default::default()
            });
        }

        let message =
            TimestampedMessage::from_mimi_content_result(content, ds_timestamp, sender, group);
        Ok(HandledMessages {
            new_messages: vec![message],
            ..Default::default()
        })
    }

    /// Applies a message another device of ours sent through the self group.
    /// Returns the chats whose messages changed.
    async fn handle_self_group_app_message(
        &self,
        txn: &mut WriteDbTransaction<'_>,
        message: SelfGroupAppMessage,
        ds_timestamp: TimeStamp,
    ) -> anyhow::Result<Vec<ChatId>> {
        match message {
            SelfGroupAppMessage::RedeemedTokens(redeemed) => {
                privacy_pass::apply_redeemed_tokens(txn, &[redeemed]).await?;
                Ok(Vec::new())
            }
            SelfGroupAppMessage::DeletedMessages(deleted) => {
                // Each device expires requests on its own. The sibling may have
                // deleted the messages of a request that expired there, before
                // our own expiry ran.
                if !deleted.event_ids.is_empty() {
                    Box::pin(request_expiry::expire_due(
                        txn,
                        self.signing_key(),
                        *ds_timestamp,
                    ))
                    .await?;
                }
                apply_deleted_messages(txn, &deleted).await
            }
            SelfGroupAppMessage::Unknown => {
                debug!("skipping a self group application message of an unknown kind");
                Ok(Vec::new())
            }
        }
    }

    /// Reconciles an inbound message whose Mimi ID we already store. Returns
    /// true if the message was known.
    async fn reconcile_known_message(
        &self,
        txn: &mut WriteDbTransaction<'_>,
        group: &Group,
        content: &MimiContent,
        sender: &UserId,
        ds_timestamp: TimeStamp,
    ) -> anyhow::Result<bool> {
        let Ok(mimi_id) = MimiId::calculate(group.group_id(), sender, content) else {
            return Ok(false);
        };
        let Some(mut existing) = ChatMessage::load_by_mimi_id(&mut *txn, &mimi_id).await? else {
            // A Mimi ID in the edit history is a superseded version of a
            // message. Applying it again would revert a newer edit.
            let is_superseded_edit = MessageEdit::find_message_id(&mut *txn, &mimi_id)
                .await?
                .is_some();
            if is_superseded_edit {
                info!(?mimi_id, "Ignoring replay of a superseded message edit");
            }
            return Ok(is_superseded_edit);
        };

        if sender == self.user_id() && !existing.is_sent() {
            info!(
                message_id = ?existing.id(),
                "Own message echo confirms an unconfirmed send"
            );
            // A message that replaced an earlier one keeps its timestamp and,
            // unless it is a deletion, records the echo timestamp as the edit
            // time (mirrors the post-processing of a confirmed send in the
            // outbound service).
            let is_replacement = existing.message().is_replacement();
            let is_deletion = existing.message().is_deleted();
            if is_replacement {
                existing
                    .mark_as_sent(&mut *txn, existing.timestamp().into())
                    .await?;
                if !is_deletion {
                    existing.set_edited_at(ds_timestamp);
                    confirm_own_edit(&mut *txn, &existing, ds_timestamp).await?;
                }
                existing.update(&mut *txn).await?;
            } else {
                existing.mark_as_sent(&mut *txn, ds_timestamp).await?;
            }
            ChatMessageQueue::remove(txn, existing.id()).await?;
            if existing.status() != MessageStatus::Deleted {
                Chat::mark_as_read_until_message_id(
                    txn,
                    existing.chat_id(),
                    existing.id(),
                    self.user_id(),
                )
                .await?;
            }
        } else {
            info!(?mimi_id, "Ignoring duplicate of an already known message");
        }

        Ok(true)
    }

    /// Apply an incoming reaction (add or retraction) to the targeted message.
    ///
    /// Returns a notification if another user reacted to one of our own
    /// messages, and the chat id whose notification content changed silently
    /// if a reaction on one of our own messages was retracted.
    async fn handle_reaction(
        &self,
        txn: &mut WriteDbTransaction<'_>,
        group: &Group,
        content: &MimiContent,
        sender: &UserId,
        ds_timestamp: TimeStamp,
    ) -> anyhow::Result<(Option<ReactionNotification>, Option<ChatId>)> {
        // Retraction: `replaces` the previously sent reaction with an empty body.
        if let Some(replaced_mimi_id) = content.replaces.map(MimiId::from) {
            let mut changed_chat = None;
            if let Some(target_mimi_id) =
                Reaction::delete_by_mimi_id(&mut *txn, &replaced_mimi_id).await?
                && let Some(target) =
                    ChatMessage::load_by_mimi_id(&mut *txn, &target_mimi_id).await?
            {
                txn.notifier().update(target.id());
                if target.message().sender() == Some(self.user_id()) {
                    changed_chat = Some(target.chat_id());
                }
            }
            return Ok((None, changed_chat));
        }

        // Add: `in_reply_to` references the reacted-to message.
        let Some(target_mimi_id) = content.in_reply_to.map(MimiId::from) else {
            warn!("Received reaction without in_reply_to, ignoring");
            return Ok((None, None));
        };

        let Some(target) = ChatMessage::load_by_mimi_id(&mut *txn, &target_mimi_id).await? else {
            warn!("Received reaction for unknown message, ignoring");
            return Ok((None, None));
        };

        let NestedPart::SinglePart { content: body, .. } = &content.nested_part else {
            return Ok((None, None));
        };
        let emoji = String::from_utf8(body.clone()).context("Reaction emoji is not valid UTF-8")?;

        let chat_id = target.chat_id();
        // Notify only when someone else reacts to a message we sent.
        let notify = sender != self.user_id() && target.message().sender() == Some(self.user_id());

        let reaction_mimi_id = MimiId::calculate(group.group_id(), sender, content)?;
        let reaction = Reaction::new(
            reaction_mimi_id,
            target_mimi_id,
            chat_id,
            sender.clone(),
            emoji.clone(),
            ds_timestamp,
        );
        reaction.store(&mut *txn).await?;
        txn.notifier().update(target.id());

        let notification = notify.then(|| ReactionNotification {
            chat_id,
            reactor: sender.clone(),
            emoji,
            created_at: *ds_timestamp,
            original_chat_message: target,
        });
        Ok((notification, None))
    }

    async fn read_receipts_enabled(&self) -> bool {
        self.user_setting::<ReadReceiptsSetting>()
            .await
            .map(|setting| setting.0)
            .unwrap_or(true)
    }

    async fn handle_proposal_message(
        &self,
        txn: &mut WriteDbTransaction<'_>,
        group: &mut VerifiedGroup,
        proposal: QueuedProposal,
        ds_timestamp: TimeStamp,
    ) -> anyhow::Result<Vec<TimestampedMessage>> {
        let mut messages = Vec::new();

        let Sender::Member(sender_index) = proposal.sender() else {
            bail!("No external senders supported yet");
        };

        // A peer re-sends an identical self-remove proposal when it retries a leave
        // that did not change the epoch. Storing it again is a no-op, but we must
        // not emit the system message or apply the role change twice.
        if group
            .group()
            .mls_group()
            .pending_proposals()
            .any(|pending| pending.proposal_reference_ref() == proposal.proposal_reference_ref())
        {
            debug!("Ignoring duplicate proposal");
            return Ok(vec![]);
        }

        let removed_index = removed_client(&proposal)
            .context("Only Removes and SelfRemoves are supported for now")?;

        let Some(removed_credential) = group.credential_at(removed_index)? else {
            warn!("Removed user credential not found");
            return Ok(vec![]);
        };
        let removed = removed_credential.user_id();

        let Some(sender_credential) = group.credential_at(*sender_index)? else {
            warn!("Sender credential not found");
            return Ok(vec![]);
        };
        let sender = sender_credential.user_id();

        ensure!(
            sender == removed,
            "A user should not send remove proposals for other users"
        );

        group
            .group_mut()
            .room_state_change_role(sender, sender, RoleIndex::Outsider)?;

        messages.push(TimestampedMessage::system_message(
            SystemMessage::Remove(Some(sender.clone()), removed.clone()),
            ds_timestamp,
        ));

        // For now, we don't to anything here. The proposal
        // was processed by the MLS group and will be
        // committed with the next commit.
        group.group_mut().store_proposal(txn, proposal)?;

        Ok(messages)
    }

    #[expect(clippy::too_many_arguments)]
    async fn handle_staged_commit_message(
        &self,
        txn: &mut WriteDbTransaction<'_>,
        group: &mut VerifiedGroup,
        mut chat: Chat,
        staged_commit: StagedCommit,
        aad: Vec<u8>,
        ds_timestamp: TimeStamp,
        sender: &Sender,
        sender_user_credential: &UserCredential,
        we_were_removed: bool,
    ) -> anyhow::Result<Vec<TimestampedMessage>> {
        // StagedCommitMessage Phase 1: Confirm the chat if the recipient of
        // our request joined it. Our own siblings commit to an unconfirmed
        // connection group too, for example when a new device onboards into it.
        let mut group_messages = Vec::new();
        if chat.is_unconfirmed() {
            match AadMessage::tls_deserialize_exact_bytes(&aad)?.into_payload() {
                AadPayload::JoinConnectionGroup(join) => {
                    let message = self
                        .handle_unconfirmed_chat(
                            txn,
                            join.encrypted_friendship_package,
                            ds_timestamp,
                            sender,
                            sender_user_credential,
                            &mut chat,
                            group.group_mut(),
                        )
                        .await?;
                    group_messages.push(message);
                }
                // The recipient deletes the group right after this join.
                AadPayload::CloseConnectionGroup(_) => {
                    self.admit_connection_group_joiner(
                        group.group_mut(),
                        sender,
                        sender_user_credential,
                    )?;
                }
                AadPayload::GroupOperation(_) | AadPayload::Resync | AadPayload::DeleteGroup => {}
            }
        }

        // StagedCommitMessage Phase 2: Merge the staged commit into the group.

        // If we were removed, we set the group to inactive.
        if we_were_removed {
            let past_members = group.members().collect();
            chat.set_status(&mut *txn, ChatStatus::inactive(past_members))
                .await?;

            // Removal from the self group means a sibling device unlinked us,
            // or deleted the account if the commit also closes the self group.
            // Record it so the app can act on it, this launch or a later one.
            if group.group().is_self_group() {
                if GroupAppData::has_tombstone(staged_commit.group_context().extensions()) {
                    AccountDeletion::self_group_closed(&mut *txn).await?;
                } else {
                    error!("this device was unlinked by another device of this user");
                    OwnClientInfo::mark_account_unlinked(&mut *txn, UnlinkReason::Unlinked).await?;
                }
            }
        }
        let (messages_from_commit, group_data) = group
            .merge_pending_commit(&mut *txn, staged_commit, ds_timestamp)
            .await?;

        group_messages.extend(messages_from_commit);

        if let Some(group_data) = group_data {
            let (chat_title, group_profile_part) =
                group_data.into_parts(group.identity_link_wrapper_key());
            if let Some(external_group_profile) = group_profile_part {
                Self::schedule_fetch_group_profile(
                    &mut *txn,
                    chat.group_id().clone(),
                    sender_user_credential.user_id().clone(),
                    ds_timestamp,
                    external_group_profile,
                    false,
                )
                .await?;
            }
            // Update chat title according to new group data
            if let Some(title) = chat_title {
                update_chat_title(
                    txn,
                    &mut chat,
                    sender_user_credential.user_id(),
                    title,
                    ds_timestamp,
                    &mut group_messages,
                )
                .await?;
            }
        }

        Ok(group_messages)
    }

    /// Ends the outgoing request of `chat` through the `closer` and deletes it
    /// with `tombstone` at `ds_timestamp`. When no tombstone is provided, we
    /// assume the request expired or a sibling retracted it.
    async fn end_outgoing_request(
        txn: &mut WriteDbTransaction<'_>,
        chat: &mut Chat,
        tombstone: Option<&GroupTombstone>,
        closer: &UserId,
        ds_timestamp: TimeStamp,
    ) -> Result<()> {
        if outgoing_requests::close_if_already_connected(txn, chat, tombstone, closer, ds_timestamp)
            .await?
        {
            return Ok(());
        }
        if !request_expiry::close_if_expired(txn, chat, *ds_timestamp).await? {
            persistence::erase(txn, chat).await?;
        }
        Ok(())
    }

    #[expect(clippy::too_many_arguments)]
    async fn handle_unconfirmed_chat(
        &self,
        txn: &mut WriteDbTransaction<'_>,
        encrypted_friendship_package: EncryptedFriendshipPackage,
        ds_timestamp: TimeStamp,
        sender: &Sender,
        sender_user_credential: &UserCredential,
        chat: &mut Chat,
        group: &mut Group,
    ) -> Result<TimestampedMessage, anyhow::Error> {
        self.admit_connection_group_joiner(group, sender, sender_user_credential)?;

        let system_message = outgoing_requests::confirm(
            txn,
            chat,
            sender_user_credential,
            &encrypted_friendship_package,
        )
        .await?;
        outgoing_requests::close_targeted_request_to(
            txn,
            self.signing_key(),
            sender_user_credential.user_id(),
            ds_timestamp,
        )
        .await?;

        Ok(TimestampedMessage::system_message(
            system_message,
            ds_timestamp,
        ))
    }

    /// Checks that `sender` joined the connection group with an external
    /// commit, and enters `joiner` into the room state as if we had invited
    /// it. We did not know its user id when we created the room.
    fn admit_connection_group_joiner(
        &self,
        group: &mut Group,
        sender: &Sender,
        joiner: &UserCredential,
    ) -> Result<()> {
        ensure!(
            matches!(sender, Sender::NewMemberCommit),
            "Incoming commit to ConnectionGroup was not an external commit"
        );
        group.room_state_change_role(self.user_id(), joiner.user_id(), RoleIndex::Regular)?;
        Ok(())
    }

    /// Handles a recipient's join of an outgoing request that this device
    /// cannot process, since it onboards into the connection group at a later
    /// epoch. Keeps the join if the onboarding is still to come, and confirms
    /// the request otherwise.
    ///
    /// `message` is the T leg for APQ groups. Returns `None` if `message` is no
    /// such join.
    async fn handle_join_before_onboarding(
        txn: &mut WriteDbTransaction<'_>,
        message: &ProtocolMessage,
        ds_timestamp: TimeStamp,
    ) -> Result<Option<QsMessageOutcome>> {
        if !message.is_external() {
            return Ok(None);
        }
        let group_id = message.group_id();
        if Resync::onboards_outgoing_request(&mut *txn, group_id).await? {
            let Some(friendship_package) = outgoing_requests::join_friendship_package(message)?
            else {
                return Ok(None);
            };
            Resync::record_acceptance(&mut *txn, group_id, &friendship_package).await?;
            info!(?group_id, "Kept the recipient's join for the onboarding");
            return Ok(Some(QsMessageOutcome::empty()));
        }

        let Some(mut chat) = Chat::load_by_group_id(&mut *txn, group_id).await? else {
            return Ok(None);
        };
        if !chat.is_unconfirmed() {
            return Ok(None);
        }
        let group = Group::load(&mut *txn, group_id)
            .await?
            .with_context(|| format!("No group found for group ID {group_id:?}"))?;
        if message.epoch() >= group.mls_group().epoch() {
            return Ok(None);
        }
        let Some(friendship_package) = outgoing_requests::join_friendship_package(message)? else {
            return Ok(None);
        };

        let system_message =
            outgoing_requests::confirm_missed_join(txn, &mut chat, &group, &friendship_package)
                .await?;
        info!(chat_id = %chat.id(), "Confirmed the outgoing request from a missed join");
        let message = TimestampedMessage::system_message(system_message, ds_timestamp);
        let messages = Self::store_new_messages(&mut *txn, chat.id(), vec![message]).await?;
        Ok(Some(QsMessageOutcome::messages(
            messages,
            Vec::new(),
            vec![chat.id()],
        )))
    }

    async fn handle_user_profile_key_update(
        &self,
        txn: &mut WriteDbTransaction<'_>,
        params: UserProfileKeyUpdateParams,
    ) -> anyhow::Result<()> {
        // Don't update the profile if the chat is blocked
        let chat_id = ChatId::try_from(&params.group_id)?;
        if BlockedContact::check_blocked_chat(&mut *txn, chat_id).await? {
            bail!(BlockedContactError);
        }

        // Phase 1: Load the group and the sender. Self-group leaves carry a
        // self-group credential instead of a user credential, so the sender of
        // a self-group update is a sibling device of the own user.
        let Some(group) = Group::load_verified(&mut *txn, &params.group_id).await? else {
            if let Some(chat) = Chat::load_by_group_id(&mut *txn, &params.group_id).await?
                && let ChatStatus::Inactive(_) = chat.status()
            {
                return Ok(());
            }
            bail!("No group found");
        };
        let sender_credential = if group.is_self_group() {
            self.inner.key_store.signing_key.credential().clone()
        } else {
            group
                .credential_at(params.sender_index)?
                .context("No sender credential found")?
        };
        let sender = sender_credential.user_id();

        // Phase 2: Decrypt the new user profile key
        let new_user_profile_key = UserProfileKey::decrypt(
            group.identity_link_wrapper_key(),
            &params.user_profile_key,
            sender,
        )?;

        // Phase 3: Fetch and store the (new) user profile and key
        Self::schedule_fetch_user_profile(txn, (sender_credential, new_user_profile_key)).await?;

        Ok(())
    }

    /// Convenience function that takes a list of `QueueMessage`s retrieved from
    /// the QS, decrypts them, and processes them.
    pub async fn fully_process_qs_messages(
        &self,
        qs_messages: Vec<QueueMessage>,
    ) -> ProcessedQsMessages {
        let mut result = ProcessedQsMessages::default();
        let num_messages = qs_messages.len();
        let read_receipts_enabled = self.read_receipts_enabled().await;

        let started = Instant::now();

        // Process each qs message individually
        //
        // Each loop iteration MUST be a cancel-safe and process-safe future. The former is
        // important because the app can be shut down any time. The latter is important because the
        // QS messages are processed in the foreground and background handlers.
        for qs_message in qs_messages {
            // Start an outer transaction where the ratchet is loaded and updated. A savepoint after
            // the ratchet is loaded is passed to the processing of the QS message. This savepoint
            // can be rolled back but this transaction MUST be committed. It is needed to make sure
            // that processing is cancel-safe.
            let mut connection = match self.db().write().await {
                Ok(c) => c,
                Err(error) => {
                    error!(%error, "Failed to start the ratchet transaction");
                    return result;
                }
            };

            let mut txn = match connection.begin().await {
                Ok(txn) => txn,
                Err(error) => {
                    error!(%error, "Failed to start the ratchet transaction");
                    return result;
                }
            };

            // Decrypt and process the message (and Box the large future)
            let outcome = match Box::pin(self.decrypt_and_process_qs_message(
                &mut txn,
                qs_message,
                read_receipts_enabled,
            ))
            .await
            {
                Ok(outcome) => outcome,
                Err(error) => {
                    error!(%error, "Fatal error when processing a QS message; stopping loop");
                    return result;
                }
            };

            // Only a committed message counts as processed, because the caller
            // acks processed messages and the server then deletes them.
            if let Err(error) = txn.commit().await {
                error!(%error, "Failed to commit the ratchet transaction; stopping loop");
                return result;
            }

            result.processed += 1;
            result.merge(outcome);

            connection.notify();
        }

        debug!(elapsed = ?started.elapsed(), num_messages, "Processed QS messages");

        result.chats_with_changed_notifications.sort_unstable();
        result.chats_with_changed_notifications.dedup();
        result
    }

    /// Discards the pending group creations after the grace period has passed
    /// and the confirmation wasn't received in the queue.
    pub async fn discard_unconfirmed_group_creations(
        &self,
        drained_at: DateTime<Utc>,
    ) -> sqlx::Result<()> {
        self.db()
            .write()
            .await?
            .with_transaction(async |txn| {
                PendingGroupCreation::discard_unconfirmed(txn, drained_at).await
            })
            .await
    }

    #[cfg(any(test, feature = "test_utils"))]
    pub async fn pending_group_creations(&self) -> sqlx::Result<i64> {
        PendingGroupCreation::count(self.db().read().await?).await
    }

    /// Returns the outcome to merge once `txn` is committed, or `Err` if the
    /// processing should be aborted.
    async fn decrypt_and_process_qs_message(
        &self,
        txn: &mut WriteDbTransaction<'_>,
        qs_message: QueueMessage,
        read_receipts_enabled: bool,
    ) -> sqlx::Result<QsMessageOutcome> {
        let qs_message_payload =
            match StorableQsQueueRatchet::decrypt_qs_queue_message(txn, qs_message).await {
                Ok(Some(qs_message_payload)) => qs_message_payload,
                Ok(None) => {
                    // Skip the message if it is behind the ratchet (replay)
                    return Ok(QsMessageOutcome::empty());
                }
                Err(error) => {
                    // Cannot decrypt or deserialize the message's container
                    error!(%error, "QS queue message decryption failed; dropping message");
                    return Ok(QsMessageOutcome::dropped(error));
                }
            };

        let qs_message_plaintext = match qs_message_payload.extract() {
            Ok(extracted) => extracted,
            Err(error) => {
                error!(%error, "Extracting message failed; dropping message");
                return Ok(QsMessageOutcome::dropped(error));
            }
        };

        // We create a nested savepoint transaction that we can rollback independently from
        // the parent txn which contains the updates done to the queue ratchet.
        //
        // If the handler fails, we want to *silently* rollback this savepoint, while always
        // committing the parent one.
        let mut savepoint_txn = txn.begin().await?;

        match Box::pin(self.process_qs_message(
            &mut savepoint_txn,
            qs_message_plaintext,
            read_receipts_enabled,
        ))
        .await
        {
            Ok(outcome) => {
                savepoint_txn.commit().await?;
                Ok(outcome)
            }
            Err(error) if error.downcast_ref::<BlockedContactError>().is_some() => {
                info!("Dropping message from blocked contact");
                Ok(QsMessageOutcome::empty())
            }
            Err(error) => match error.downcast::<sqlx::Error>() {
                Ok(error) if error.as_database_error().is_some() => {
                    // Fatal database error, stop processing
                    Err(error)
                }
                Ok(error) => {
                    error!(%error, "Processing message failed with a recoverable database error; continue");
                    Ok(QsMessageOutcome::dropped(error))
                }
                Err(error) => {
                    error!(%error, "Processing message failed; continue");
                    Ok(QsMessageOutcome::dropped(error))
                }
            },
        }
    }
}

/// The key package batch announced in the SafeAAD of our own echoed commit.
///
/// `None` for any other message, and for own commits without the component.
/// On this path the `DsCommitResponse` that carries the batch id has not
/// arrived yet, so the id has to come from the commit itself.
fn own_commit_key_package_batch(
    processed_message: &ProcessedMessage,
) -> anyhow::Result<Option<KeyPackageBatchId>> {
    if !matches!(
        processed_message.content(),
        ProcessedMessageContent::OwnPendingCommit
    ) {
        return Ok(None);
    }
    let Some(commit_data) = extract_virtual_client_commit_data(processed_message)? else {
        return Ok(None);
    };
    Ok(commit_data.key_package_uploads().next().map(From::from))
}

/// Logs a merged commit. `group` must already be in the new epoch.
fn log_processed_commit(group: &VerifiedGroup, sender: &Sender) {
    let group = group.group();
    let sender_index = match sender {
        Sender::Member(index) => Some(index.u32()),
        _ => None,
    };
    info!(
        group_id = ?group.group_id(),
        epoch = group.mls_group().epoch().as_u64(),
        pq_epoch = group.pq().map(|pq| pq.mls_group.epoch().as_u64()),
        sender_index,
        "processed commit"
    );
}

#[cfg(test)]
mod tests {
    use aircommon::credentials::test_utils::random_user_signing_key;
    use aircommon::{
        credentials::{
            keys::{LeafSigningKeyRef, SelfGroupSigningKey},
            test_utils::create_test_credentials,
        },
        crypto::{
            RatchetDecryptionKey,
            aead::keys::{IdentityLinkWrapperKey, PushTokenEarKey, WelcomeAttributionInfoEarKey},
            hpke::ClientIdDecryptionKey,
            kdf::keys::{RatchetSecret, SiblingSecret},
            signatures::keys::{QsClientSigningKey, QsUserSigningKey},
        },
        identifiers::{QsClientId, QsUserId},
        messages::{
            FriendshipToken,
            client_ds::{QsQueueMessagePayload, QsQueueMessageType, QsQueueRatchet},
        },
    };
    use openmls::{
        components::vc_derivation_info::KeyPackageUpload, prelude::tls_codec::Serialize as _,
    };
    use openmls_traits::OpenMlsProvider as _;
    use uuid::Uuid;

    use crate::{
        clients::{api_clients::ApiClients, create_user::QsRegisteredUserState},
        db::access::DbAccess,
        groups::{NewGroupContext, openmls_provider::AirOpenMlsProvider, self_group::SelfGroup},
        key_stores::MemoryUserKeyStore,
        utils::{global_lock::GlobalLock, persistence::open_db_in_memory},
    };

    use super::*;

    /// A user without a server. Enough for queue messages that need no
    /// network access.
    async fn offline_user(db: DbAccess) -> anyhow::Result<CoreUser> {
        let user_id = UserId::random("example.com".parse()?);
        let (_, signing_key) = create_test_credentials(user_id.clone());
        let key_store = MemoryUserKeyStore {
            signing_key,
            qs_client_signing_key: QsClientSigningKey::generate()?,
            qs_user_signing_key: QsUserSigningKey::generate()?,
            qs_queue_decryption_key: RatchetDecryptionKey::generate()?,
            qs_client_id_encryption_key: ClientIdDecryptionKey::generate()?
                .encryption_key()
                .clone(),
            push_token_ear_key: PushTokenEarKey::random()?,
            sibling_secret: SiblingSecret::random()?,
            friendship_token: FriendshipToken::random()?,
            wai_ear_key: WelcomeAttributionInfoEarKey::random()?,
        };
        let state = QsRegisteredUserState::new(
            key_store,
            QsUserId::random(),
            QsClientId::random(&mut rand::rng()),
        );
        let lock_file = tempfile::NamedTempFile::new()?;
        Ok(state.persist().await?.into_self_user(
            db,
            Uuid::new_v4(),
            ApiClients::new(user_id.domain().clone(), None),
            GlobalLock::from_path(lock_file.path())?,
        ))
    }

    #[tokio::test]
    async fn failed_commit_leaves_message_unprocessed() -> anyhow::Result<()> {
        let db = DbAccess::for_tests(open_db_in_memory().await?);
        let ratchet_secret = RatchetSecret::random()?;
        StorableQsQueueRatchet::initialize(db.write().await?, ratchet_secret.clone()).await?;
        let user = offline_user(db.clone()).await?;

        // An empty payload fails to extract. The message is dropped without
        // network access, and its ratchet update is still committed.
        let payload = QsQueueMessagePayload {
            timestamp: TimeStamp::now(),
            message_type: QsQueueMessageType::UserProfileKeyUpdate,
            payload: Vec::new(),
        };
        let mut qs_ratchet: QsQueueRatchet = ratchet_secret.try_into()?;
        let mut messages = Vec::new();
        for _ in 0..3 {
            messages.push(qs_ratchet.encrypt(&payload)?);
        }

        // A deferred foreign key violation fails the commit that moves the
        // ratchet past the second message, like a full disk would.
        sqlx::raw_sql(
            "CREATE TABLE commit_blocker (
                id INTEGER PRIMARY KEY,
                parent INTEGER REFERENCES commit_blocker (id) DEFERRABLE INITIALLY DEFERRED
            );
            CREATE TRIGGER fail_commit AFTER UPDATE ON queue_ratchet
            WHEN NEW.sequence_number = 2
            BEGIN
                INSERT INTO commit_blocker (id, parent) VALUES (1, 2);
            END;",
        )
        .execute(db.write().await?.as_mut())
        .await?;

        let processed = user.fully_process_qs_messages(messages.clone()).await;
        assert_eq!(processed.processed, 1);
        assert_eq!(processed.errors.len(), 1);
        let ratchet = StorableQsQueueRatchet::load(db.read().await?).await?;
        assert_eq!(ratchet.sequence_number(), 1);

        // A retry of the whole batch skips the committed first message as a
        // replay and commits the other two.
        sqlx::query("DROP TRIGGER fail_commit")
            .execute(db.write().await?.as_mut())
            .await?;
        let processed = user.fully_process_qs_messages(messages).await;
        assert_eq!(processed.processed, 3);
        assert_eq!(processed.errors.len(), 2);
        let ratchet = StorableQsQueueRatchet::load(db.read().await?).await?;
        assert_eq!(ratchet.sequence_number(), 3);

        Ok(())
    }

    /// The DS fans our own key package upload commit back to us before it
    /// sends the `DsCommitResponse`. That echo has to yield the same batch id
    /// the response would have carried, otherwise the pending upload job is
    /// abandoned and the uploaded key packages are deleted.
    #[tokio::test(flavor = "multi_thread")]
    async fn own_pending_commit_yields_announced_batch_id() -> anyhow::Result<()> {
        let pool = DbAccess::for_tests(open_db_in_memory().await?);
        let user_id = UserId::random("example.com".parse()?);
        let signing_key =
            SelfGroupSigningKey::generate(Uuid::new_v4(), &random_user_signing_key())?;
        let leaf_signer = LeafSigningKeyRef::SelfGroup(&signing_key);

        let mut connection = pool.write().await?;
        connection
            .with_transaction(async |txn| -> anyhow::Result<()> {
                OwnClientInfo {
                    qs_user_id: QsUserId::random(),
                    qs_client_id: QsClientId::random(&mut rand::rng()),
                    user_id: user_id.clone(),
                    client_id: Uuid::new_v4(),
                    self_group_id: None,
                    self_group_signing_key: None,
                }
                .store(&mut *txn)
                .await?;

                let t_group_id = GroupId::from(QualifiedGroupId::new(
                    Uuid::new_v4(),
                    "example.com".parse()?,
                ));
                let pq_group_id = GroupId::from(QualifiedGroupId::new(
                    Uuid::new_v4(),
                    "example.com".parse()?,
                ));
                let (group, _params) = Group::create_apq_group(
                    &mut *txn,
                    leaf_signer,
                    user_id.clone(),
                    IdentityLinkWrapperKey::random()?,
                    t_group_id,
                    pq_group_id,
                    NewGroupContext::SelfGroup(GroupData::empty()),
                    None,
                    None,
                )?;
                group.store(&mut *txn).await?;
                assert!(
                    OwnClientInfo::claim_self_group(&mut *txn, group.group_id(), &signing_key)
                        .await?
                );

                let mut self_group = SelfGroup::load(&mut *txn).await?.context("no self-group")?;
                // Creating the self group registers its initial derivation epoch.
                let epoch_id = {
                    let provider = AirOpenMlsProvider::new(txn.as_mut());
                    self_group
                        .group()
                        .mls_group()
                        .newest_vc_derivation_epoch(provider.storage())?
                        .context("no derivation epoch in the self-group")?
                };
                let leaf_index = self_group.group().mls_group().own_leaf_index();
                let upload = KeyPackageUpload {
                    epoch_id: epoch_id.clone(),
                    leaf_index,
                    generation: 3,
                    key_package_info: Vec::new(),
                };
                let params =
                    self_group.stage_key_package_upload(&mut *txn, &signing_key, upload)?;

                let (t_commit, _pq_commit) = params.bundle.commit.split();
                let echoed_commit =
                    MlsMessageIn::tls_deserialize_exact_bytes(&t_commit.tls_serialize_detached()?)?
                        .try_into_protocol_message()?;

                let provider = AirOpenMlsProvider::new(txn.as_mut());
                let processed = self_group
                    .group_mut()
                    .mls_group_mut()
                    .process_message(&provider, echoed_commit)?;
                assert!(matches!(
                    processed.content(),
                    ProcessedMessageContent::OwnPendingCommit
                ));

                assert_eq!(
                    own_commit_key_package_batch(&processed)?,
                    Some(KeyPackageBatchId {
                        epoch_id,
                        leaf_index,
                        generation: 3,
                    })
                );

                Ok(())
            })
            .await
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_new_member_proposal_is_rejected() -> anyhow::Result<()> {
        use aircommon::mls_group_config::default_leaf_node_capabilities;
        use openmls::prelude::{
            BasicCredential, CredentialWithKey, JoinProposal, KeyPackage, OpenMlsProvider,
        };
        use openmls_basic_credential::SignatureKeyPair;
        use openmls_rust_crypto::OpenMlsRustCrypto;

        use crate::{
            groups::NewMemberProposalRejected,
            job::pending_chat_operation::tests::setup_group_and_chat,
        };

        let (pool, mut group, _chat_id, signing_key) = Box::pin(setup_group_and_chat()).await?;
        let mls_group = group.group().mls_group();
        let ciphersuite = mls_group.ciphersuite();

        let provider = OpenMlsRustCrypto::default();
        let signer = SignatureKeyPair::new(ciphersuite.signature_algorithm())?;
        let key_package = KeyPackage::builder()
            .leaf_node_capabilities(default_leaf_node_capabilities())
            .build(
                ciphersuite,
                &provider,
                &signer,
                CredentialWithKey {
                    credential: BasicCredential::new(b"outsider".to_vec()).into(),
                    signature_key: signer.public().into(),
                },
            )?
            .into_key_package();
        let proposal = JoinProposal::new::<<OpenMlsRustCrypto as OpenMlsProvider>::StorageProvider>(
            key_package,
            mls_group.group_id().clone(),
            mls_group.epoch(),
            &signer,
        )?;
        let proposal =
            MlsMessageIn::tls_deserialize_exact_bytes(&proposal.tls_serialize_detached()?)?
                .try_into_protocol_message()?;

        let api_clients =
            ApiClients::new(signing_key.credential().user_id().domain().clone(), None);
        let mut connection = pool.write().await?;
        let mut txn = connection.begin().await?;
        let error = group
            .group_mut()
            .process_message(&mut txn, &api_clients, signing_key.credential(), proposal)
            .await
            .err()
            .context("the new member proposal is processed")?;
        assert!(error.is::<NewMemberProposalRejected>(), "{error:?}");
        Ok(())
    }
}
