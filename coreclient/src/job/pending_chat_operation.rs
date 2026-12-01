// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

use aircommon::{
    credentials::{
        RoomPolicyIdentity, UserCredential,
        keys::{LeafSigningKeyRef, SelfGroupSigningKey, UserSigningKey},
    },
    crypto::{aead::keys::WelcomeAttributionInfoEarKey, indexed_aead::keys::UserProfileKey},
    identifiers::{QsReference, QualifiedGroupId, UserId},
    messages::client_ds_out::{
        ApqGroupOperationParamsOut, DeleteGroupParamsOut, GroupOperationParamsOut,
        SelfRemoveParamsOut,
    },
    time::TimeStamp,
    virtual_client::KeyPackageBatchId,
};
use airprotos::client::{
    component::GroupTombstone,
    group::GroupData,
    self_group::{LinkedDevice, SelfGroupMessage, SettingsUpdate, TokenSeed},
};
use anyhow::{Context as _, anyhow, bail};
use apqmls::{commit_builder::ApqCommitMessageBundle, messages::ApqKeyPackage};
use chrono::{DateTime, Duration, Utc};
use mimi_room_policy::RoleIndex;
use openmls::{group::GroupId, prelude::KeyPackageRef};
use serde::{Deserialize, Serialize};
use sqlx::{query, query_as, query_scalar};
use tracing::{error, info, warn};
use uuid::Uuid;

use crate::{
    Chat, ChatAttributes, ChatId, ChatMessage, ChatStatus, Contact, SystemMessage,
    chats::{self, GroupDataExt, messages::TimestampedMessage},
    clients::{
        CoreUser,
        api_clients::ApiClients,
        block_contact, contact_verification,
        linked_devices::merge_device_entry_locally,
        multi_device::device_link::{DeviceLink, DeviceLinkFailure},
        own_client_info::OwnClientInfo,
        update_key::update_chat_attributes,
        user_settings::{SettingChanges, SettingsUpdateExt},
    },
    contacts::{ContactAddInfos, ContactKeyPackage},
    db::access::{WriteConnection, WriteDbTransaction},
    groups::{
        Group, PreparedInvitee, VerifiedGroup, client_auth_info::StorableUserCredential,
        handle_group_closed_on_ds, handle_group_not_found_on_ds, self_group::SelfGroup,
    },
    job::{
        Job, JobContext, JobContextReadConnection, JobError,
        chat_operation::{ChatOperationError, DerivationEpoch},
        recoverable::{Recoverable, RecoverableCause},
    },
    key_stores::{
        indexed_keys::StorableIndexedKey,
        key_package_refs::{delete_orphaned_key_packages, mark_key_packages_as_live},
    },
    outbound_service::timed_tasks::{TimedTask, TimedTaskKind},
    privacy_pass, usernames,
};

// Having separate retry intervals for test and non-test is a hack until we can
// pass "now" directly into OutboundService runs.

#[cfg(not(any(test, feature = "test_utils")))]
const RETRY_INTERVAL: Duration = Duration::seconds(5);
#[cfg(any(test, feature = "test_utils"))]
const RETRY_INTERVAL: Duration = Duration::seconds(1);

/// Failed attempts before a pending operation is given up on.
const MAX_RETRIES: u32 = 5;

#[derive(Clone, Serialize, Deserialize)]
pub(crate) enum OperationType {
    Leave(Box<SelfRemoveParamsOut>),
    Delete(Box<DeleteGroupParamsOut>),
    ApqDelete {
        commit: Box<ApqCommitMessageBundle>,
    },
    Other {
        params: Box<GroupOperationParamsOut>,
        /// New chat picture (if any)
        ///
        /// It was already uploaded as part of the external group profile but is not yet set as the
        /// chat picture.
        #[serde(with = "serde_bytes")]
        new_chat_picture: Option<Vec<u8>>,
    },
    ApqOther {
        params: Box<ApqGroupOperationParamsOut>,
        /// New chat picture (if any)
        ///
        /// It was already uploaded as part of the external group profile but is not yet set as the
        /// chat picture.
        #[serde(with = "serde_bytes")]
        new_chat_picture: Option<Vec<u8>>,
    },
    SelfGroupMessages {
        params: Box<ApqGroupOperationParamsOut>,
        /// The drained outbox this commit carries. When the commit is accepted,
        /// each message completes the parked changes it asserts: only those
        /// still holding the sent value are done, so a change re-parked while
        /// the commit was in flight is re-issued rather than lost.
        messages: Vec<SelfGroupMessage>,
    },
    TokenSeeds {
        params: Box<ApqGroupOperationParamsOut>,
        /// The seeds this commit publishes. When the commit is accepted they
        /// become the agreed seeds of their keys, because the DS ordering that
        /// accepted the commit is what decides the first writer.
        seeds: Vec<TokenSeed>,
    },
    SelfGroupKeyPackageUpload {
        params: Box<ApqGroupOperationParamsOut>,
        batch_id: KeyPackageBatchId,
        plain_refs: Vec<KeyPackageRef>,
        apq_refs: Vec<KeyPackageRef>,
    },
    SelfGroupRemove {
        params: Box<ApqGroupOperationParamsOut>,
    },
    SelfGroupAdd {
        params: Box<ApqGroupOperationParamsOut>,
        /// The device being added, so a terminal failure reaches its
        /// device link.
        #[serde(default)]
        client_id: Option<Uuid>,
    },
}

impl std::fmt::Display for OperationType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let label = match self {
            OperationType::Leave(_) => "leave",
            OperationType::Delete(_) => "delete",
            OperationType::ApqDelete { .. } => "apq_delete",
            OperationType::Other { .. } => "other",
            OperationType::ApqOther { .. } => "apq_other",
            OperationType::SelfGroupMessages { .. } => "self_group_messages",
            OperationType::TokenSeeds { .. } => "token_seeds",
            OperationType::SelfGroupKeyPackageUpload { .. } => "self_group_kp_upload",
            OperationType::SelfGroupRemove { .. } => "self_group_remove",
            OperationType::SelfGroupAdd { .. } => "self_group_add",
        };
        f.write_str(label)
    }
}

impl OperationType {
    fn other(params: GroupOperationParamsOut) -> Self {
        Self::other_with_picture(params, None)
    }

    fn other_with_picture(
        params: GroupOperationParamsOut,
        new_chat_picture: Option<Vec<u8>>,
    ) -> Self {
        Self::Other {
            params: Box::new(params),
            new_chat_picture,
        }
    }

    fn apq_other(params: ApqGroupOperationParamsOut) -> Self {
        Self::apq_other_with_picture(params, None)
    }

    fn apq_other_with_picture(
        params: ApqGroupOperationParamsOut,
        new_chat_picture: Option<Vec<u8>>,
    ) -> Self {
        Self::ApqOther {
            params: Box::new(params),
            new_chat_picture,
        }
    }

    fn self_group_key_package_upload(
        params: ApqGroupOperationParamsOut,
        batch_id: KeyPackageBatchId,
        plain_refs: Vec<KeyPackageRef>,
        apq_refs: Vec<KeyPackageRef>,
    ) -> Self {
        Self::SelfGroupKeyPackageUpload {
            params: Box::new(params),
            batch_id,
            plain_refs,
            apq_refs,
        }
    }

    fn is_commit(&self) -> bool {
        match self {
            OperationType::Leave(_) => false,
            OperationType::Delete(_)
            | OperationType::ApqDelete { .. }
            | OperationType::Other { .. }
            | OperationType::ApqOther { .. }
            | OperationType::SelfGroupMessages { .. }
            | OperationType::TokenSeeds { .. }
            | OperationType::SelfGroupKeyPackageUpload { .. }
            | OperationType::SelfGroupRemove { .. }
            | OperationType::SelfGroupAdd { .. } => true,
        }
    }

    fn is_delete(&self) -> bool {
        matches!(
            self,
            OperationType::Delete(_) | OperationType::ApqDelete { .. }
        )
    }

    pub(crate) fn is_leave(&self) -> bool {
        matches!(self, OperationType::Leave(_))
    }
}

/// Completes the parked changes each sent message asserts.
///
/// A change re-parked with a different value while the commit was in flight
/// stays parked and is re-issued by the outbound service.
pub(crate) async fn complete_sent_messages(
    txn: &mut WriteDbTransaction<'_>,
    messages: &[SelfGroupMessage],
) -> anyhow::Result<()> {
    for message in messages {
        match message {
            SelfGroupMessage::SettingsUpdate(update) => {
                SettingChanges::complete_sent(txn, update).await?
            }
            SelfGroupMessage::BlockedContactsUpdate(update) => {
                block_contact::persistence::complete_sent_entries(txn, &update.contacts).await?
            }
            SelfGroupMessage::DeletedChat(chat) => {
                chats::persistence::remove_staged_deletion(txn, std::slice::from_ref(chat)).await?
            }
            SelfGroupMessage::UsernamesUpdate(update) => {
                usernames::sync::complete_sent_entries(txn, &update.usernames).await?
            }
            SelfGroupMessage::ConnectionRequestsUpdate(update) => {
                chats::connection_requests::complete_sent_entries(txn, &update.requests).await?
            }
            SelfGroupMessage::ChatMutesUpdate(update) => {
                chats::persistence::complete_sent_mutes(txn, &update.chats).await?
            }
            SelfGroupMessage::ContactVerificationsUpdate(update) => {
                contact_verification::sync::complete_sent_entries(txn, &update.contacts).await?
            }
            // Seeds stage their own commit, so they never travel in a drained
            // outbox.
            SelfGroupMessage::TokenSeed(_) | SelfGroupMessage::Unknown => {}
        }
    }
    Ok(())
}

/// Gives up the parked changes a terminally failed commit carried.
///
/// Settings return to the values stored before they were touched, because the
/// local write was optimistic. A block stays applied and parked: it is not an
/// optimistic edit to undo, and it reaches the siblings on a later commit. The
/// same holds for every other kind.
async fn roll_back_sent_messages(
    txn: &mut WriteDbTransaction<'_>,
    messages: &[SelfGroupMessage],
) -> anyhow::Result<()> {
    if messages
        .iter()
        .any(|message| matches!(message, SelfGroupMessage::SettingsUpdate(_)))
    {
        SettingChanges::roll_back_and_clear(txn).await?;
    }
    Ok(())
}

#[derive(Debug)]
enum PendingChatOperationStatus {
    ReadyToRetry,
    WaitingForQueueResponse,
}

/// Represents a pending chat operation to be retried.
pub(crate) struct PendingChatOperation {
    group: VerifiedGroup,
    operation: OperationType,
    // The time at which the operation should be retried. If None, it can be
    // retried immediately.
    retry_due_at: Option<DateTime<Utc>>,
    status: PendingChatOperationStatus,
    number_of_attempts: u32,
}

impl Job for PendingChatOperation {
    type Output = Vec<ChatMessage>;

    type DomainError = ChatOperationError;

    async fn execute_logic(
        mut self,
        context: &mut JobContext<'_, '_>,
    ) -> Result<Vec<ChatMessage>, JobError<ChatOperationError>> {
        let result = self
            .execute_internal(context)
            .await
            .map_err(|error| match error {
                // A recoverable error spends an attempt, unless the database was
                // busy or the commit was stale and the job is dropped anyway
                JobError::Recoverable(recoverable)
                    if !matches!(
                        recoverable.cause,
                        RecoverableCause::Busy | RecoverableCause::Stale
                    ) =>
                {
                    self.number_of_attempts += 1;
                    if self.number_of_attempts >= MAX_RETRIES {
                        JobError::Fatal(recoverable.error.context(format!(
                            "Job failed after {MAX_RETRIES} attempts due to recoverable errors"
                        )))
                    } else {
                        JobError::Recoverable(recoverable)
                    }
                }
                e => e,
            });
        match result {
            // Clean up after an error which is not recoverable
            error @ Err(
                JobError::Fatal(_)
                | JobError::Domain(ChatOperationError::DeviceLimitReached { .. }),
            ) => {
                let failure = match &error {
                    Err(JobError::Domain(ChatOperationError::DeviceLimitReached {
                        max_devices,
                    })) => DeviceLinkFailure::DeviceLimitReached {
                        max_devices: *max_devices,
                    },
                    _ => DeviceLinkFailure::Rejected,
                };
                self.clean_up(context, Some(failure)).await;
                error
            }
            // The staged commit is stale, so only a new commit can carry its
            // operation. A self-group intent stays parked and goes out with the
            // next commit. Any other operation is dropped, as after a lost
            // epoch race.
            error @ Err(JobError::Recoverable(Recoverable {
                cause: RecoverableCause::Stale,
                ..
            })) => {
                self.clean_up(context, None).await;
                error
            }
            // Update retry_due at on errors a later attempt may get past
            Err(
                error @ (JobError::NetworkError
                | JobError::RateLimited { .. }
                | JobError::Recoverable(_)),
            ) => {
                let retry_due = context.now + RETRY_INTERVAL;
                self.update_retry_due_at(context.db.write().await?, retry_due)
                    .await?;
                let group_id = self.group.group_id();
                info!(
                    ?group_id,
                    next_retry = ?retry_due,
                    %error,
                    "Failed to execute PendingChatOperation, will retry later"
                );
                Err(error)
            }
            Err(JobError::NotFound) => {
                let group_id = self.group.group_id().clone();
                error!(?group_id, "Group not found on DS; cleaning up local state");
                context
                    .db
                    .write()
                    .await?
                    .with_transaction(async |txn| {
                        self.roll_back_self_group_intent(txn, DeviceLinkFailure::Rejected)
                            .await?;
                        handle_group_not_found_on_ds(txn, &group_id).await
                    })
                    .await?;
                Err(JobError::NotFound)
            }
            Err(JobError::GroupClosed) => {
                let group_id = self.group.group_id().clone();
                info!(?group_id, "Group closed on DS; scheduling a resync");
                context
                    .db
                    .write()
                    .await?
                    .with_transaction(async |txn| {
                        self.clean_up_in_transaction(txn, Some(DeviceLinkFailure::Rejected))
                            .await?;
                        handle_group_closed_on_ds(txn, &group_id).await
                    })
                    .await?;
                Err(JobError::GroupClosed)
            }
            res => res,
        }
    }
}

impl PendingChatOperation {
    /// Drops the operation and its staged commit. With a `roll_back` failure,
    /// the parked self-group changes it carried are given up as well, and a
    /// device add reports that failure to its device link. Otherwise they stay
    /// parked for the next commit.
    async fn clean_up(
        &mut self,
        context: &mut JobContext<'_, '_>,
        roll_back: Option<DeviceLinkFailure>,
    ) {
        let Ok(mut connection) = context.db.write().await.inspect_err(|error| {
            error!(%error, "Failed to delete pending chat operation");
        }) else {
            return;
        };
        connection
            .with_transaction(async |txn| self.clean_up_in_transaction(txn, roll_back).await)
            .await
            .inspect_err(|error| {
                error!(%error, "Failed to delete pending chat operation");
            })
            .ok();
    }

    async fn clean_up_in_transaction(
        &mut self,
        txn: &mut WriteDbTransaction<'_>,
        roll_back: Option<DeviceLinkFailure>,
    ) -> anyhow::Result<()> {
        if let Some(failure) = roll_back {
            self.roll_back_self_group_intent(txn, failure).await?;
        }
        self.group
            .group_mut()
            .discard_pending_commit(&mut *txn)
            .await?;
        Self::delete(txn, self.group.group_id()).await?;
        Ok(())
    }

    pub(super) fn new(group: VerifiedGroup, operation: OperationType) -> Self {
        Self {
            group,
            operation,
            retry_due_at: Utc::now().into(),
            status: PendingChatOperationStatus::ReadyToRetry,
            number_of_attempts: 0,
        }
    }

    pub fn group_id(&self) -> &GroupId {
        self.group.group_id()
    }

    pub(crate) fn is_delete(&self) -> bool {
        self.operation.is_delete()
    }

    pub(crate) fn is_waiting_for_queue_response(&self) -> bool {
        matches!(
            self.status,
            PendingChatOperationStatus::WaitingForQueueResponse
        )
    }

    /// Completes the pending intent this operation asserted, now that its commit
    /// was accepted. No-op for operations that carry no self-group state.
    async fn complete_self_group_intent(
        operation: &OperationType,
        txn: &mut WriteDbTransaction<'_>,
    ) -> anyhow::Result<()> {
        match operation {
            OperationType::SelfGroupMessages { messages, .. } => {
                complete_sent_messages(txn, messages).await
            }
            OperationType::TokenSeeds { seeds, .. } => {
                privacy_pass::complete_sent_seeds(txn, seeds).await
            }
            OperationType::SelfGroupAdd { .. } => {
                TimedTask::schedule_now(txn, TimedTaskKind::KeyPackageUpload).await?;
                Ok(())
            }
            _ => Ok(()),
        }
    }

    /// Completes the pending intent asserted by the group's pending self-group
    /// operation, if any. Called when one of our own commits is merged through
    /// the queue path, before the operation is deleted.
    pub(crate) async fn complete_self_group_intent_of_group(
        txn: &mut WriteDbTransaction<'_>,
        group_id: &GroupId,
    ) -> anyhow::Result<()> {
        if let Some(operation) = Self::load_operation_by_group_id(&mut *txn, group_id).await? {
            Self::complete_self_group_intent(&operation, txn).await?;
        }
        Ok(())
    }

    /// Gives up the pending intent on terminal failure.
    async fn roll_back_self_group_intent(
        &self,
        txn: &mut WriteDbTransaction<'_>,
        failure: DeviceLinkFailure,
    ) -> anyhow::Result<()> {
        match &self.operation {
            OperationType::SelfGroupMessages { messages, .. } => {
                roll_back_sent_messages(txn, messages).await
            }
            // The seeds were never agreed, so dropping the proposals lets a
            // later replenishment run propose again.
            OperationType::TokenSeeds { seeds, .. } => {
                privacy_pass::roll_back_sent_seeds(txn, seeds).await
            }
            // The linking flow learns of the failure through the device link.
            OperationType::SelfGroupAdd {
                client_id: Some(client_id),
                ..
            } => Ok(DeviceLink::fail_add(txn, *client_id, failure).await?),
            _ => Ok(()),
        }
    }

    pub async fn execute_internal(
        &mut self,
        context: &mut JobContext<'_, '_>,
    ) -> Result<Vec<ChatMessage>, JobError<ChatOperationError>> {
        if let PendingChatOperationStatus::WaitingForQueueResponse = self.status {
            // TODO: A self-group key package upload parks here until the
            // `DsCommitResponse` arrives via the queue. If that response is
            // lost (the DS dispatches it best-effort), the job is stuck
            // forever and blocks all further uploads.
            info!(
                group_id = ?self.group.group_id(),
                "Failed to execute PendingChatOperation for group because
                it is still waiting for a queue response",
            );
            return Err(JobError::Blocked);
        }

        let JobContext {
            api_clients,
            db,
            key_store,
            now,
            qs_client_id,
            ..
        } = context;
        let signer = &key_store.signing_key;
        let own_user_id = signer.credential().user_id().clone();

        // The DS verifies request envelopes against the sender's leaf signature key: the
        // per-device self-group key in the self group, the user key everywhere else.
        let leaf_signer =
            OwnClientInfo::signer_for_group(db.read().await?, self.group.group_id(), signer)
                .await?;
        let leaf_signer = leaf_signer.as_ref();

        let qgid = QualifiedGroupId::try_from(self.group.group_id())?;

        let is_commit = self.operation.is_commit();
        let is_delete = self.operation.is_delete();
        let is_leave = matches!(self.operation, OperationType::Leave(_));

        let api_client = api_clients.get(qgid.owning_domain())?;

        // If the group moved on since the leave proposal was staged, we have to re-create the
        // proposal.
        if let OperationType::Leave(leave_params) = &mut self.operation
            // This is always Some, because we know the MlsMessage is a PublicMessage
            && let Some(message_epoch) = leave_params.t_remove_proposal.epoch()
            && message_epoch != self.group.mls_group().epoch()
        {
            // No need to check the PQ epoch (if any) because a different PQ epoch implies a
            // different T epoch.
            let restaged = self.group.group_mut().restage_leave_group(
                db.write().await?,
                &leaf_signer,
                leave_params,
            )?;
            **leave_params = restaged;
        }

        let own_client_reference = || {
            key_store
                .create_own_client_reference(qs_client_id)
                .map_err(JobError::fatal)
        };

        let encrypt_user_profile_key =
            async |connection: JobContextReadConnection| -> Result<_, JobError<ChatOperationError>> {
                let own_user_id = key_store.signing_key.credential().user_id();
                let own_user_profile_key = UserProfileKey::load_own(connection).await?;
                let own_encrypted_user_profile_key = own_user_profile_key
                    .encrypt(self.group.identity_link_wrapper_key(), own_user_id)
                    .map_err(|e| {
                        JobError::domain(ChatOperationError::UserProfileKeyEncryptionError(e))
                    })?;
                Ok(own_encrypted_user_profile_key)
            };

        let mut new_chat_picture = None;

        // TODO: Can we avoid cloning here?
        let res = match self.operation.clone() {
            OperationType::Leave(params) => {
                api_client
                    .ds_self_remove(*params, &leaf_signer, self.group.group_state_ear_key())
                    .await
            }
            OperationType::Delete(params) => {
                api_client
                    .ds_delete_group(*params, &leaf_signer, self.group.group_state_ear_key())
                    .await
            }
            OperationType::ApqDelete { commit } => {
                api_client
                    .ds_apq_delete_group(*commit, &leaf_signer, self.group.group_state_ear_key())
                    .await
            }
            OperationType::Other {
                params,
                new_chat_picture: chat_picture,
            } => {
                new_chat_picture = chat_picture;
                let own_qs_client_reference = own_client_reference()?;
                let own_encrypted_user_profile_key =
                    encrypt_user_profile_key(db.read().await?).await?;
                // In the self group, this is the daily self-update of the T leg only. See
                // `ApqOther`.
                let client_references_signature =
                    self.group.client_references_signature(key_store, true)?;

                api_client
                    .ds_group_operation(
                        *params,
                        &leaf_signer,
                        self.group.group_state_ear_key(),
                        own_qs_client_reference,
                        own_encrypted_user_profile_key,
                        client_references_signature,
                    )
                    .await
            }
            OperationType::ApqOther {
                params,
                new_chat_picture: chat_picture,
            } => {
                new_chat_picture = chat_picture;
                let own_qs_client_reference = own_client_reference()?;
                let own_encrypted_user_profile_key =
                    encrypt_user_profile_key(db.read().await?).await?;
                // In the self group, this is the daily self-update when the PQ leg is due as well.
                // We sign the references even if they are unchanged. The QS can then catch up with
                // a reconciliation it missed.
                let client_references_signature =
                    self.group.client_references_signature(key_store, true)?;

                api_client
                    .ds_apq_group_operation(
                        *params,
                        &leaf_signer,
                        self.group.group_state_ear_key(),
                        own_qs_client_reference,
                        own_encrypted_user_profile_key,
                        client_references_signature,
                    )
                    .await
            }
            OperationType::SelfGroupMessages { params, .. }
            | OperationType::TokenSeeds { params, .. }
            | OperationType::SelfGroupRemove { params }
            | OperationType::SelfGroupAdd { params, .. }
            | OperationType::SelfGroupKeyPackageUpload { params, .. } => {
                let own_qs_client_reference = own_client_reference()?;
                let own_encrypted_user_profile_key =
                    encrypt_user_profile_key(db.read().await?).await?;
                let client_references_signature =
                    self.group.client_references_signature(key_store, false)?;

                api_client
                    .ds_apq_group_operation(
                        *params,
                        &leaf_signer,
                        self.group.group_state_ear_key(),
                        own_qs_client_reference,
                        own_encrypted_user_profile_key,
                        client_references_signature,
                    )
                    .await
            }
        };

        let mut retry_leave = false;
        let mut leave_rejected = false;
        let ds_timestamp = match res {
            Ok(ds_timestamp) => ds_timestamp,
            Err(error) => {
                if !is_leave && let Some(detail) = error.device_limit_reached() {
                    return Err(JobError::Domain(ChatOperationError::DeviceLimitReached {
                        max_devices: detail.max_devices,
                    }));
                }

                // The leave action is special in that we want to consider it successful regardless
                // of any DS errors and post-process anyway. If the DS returned an error, we'll try
                // again later, but that's just for the benefit of the server and the other chat
                // members.
                let error: JobError<ChatOperationError> = error.into();
                retry_leave = match &error {
                    // Either commit was accepted on a previous try, or another commit was faster.
                    // Either way the queue is expected to resolve it.
                    JobError::Recoverable(Recoverable {
                        cause: RecoverableCause::WrongEpoch,
                        ..
                    }) if !is_leave => {
                        self.mark_as_waiting_for_queue_response(db.write().await?)
                            .await?;
                        return Err(JobError::Blocked);
                    }
                    _ if !is_leave => return Err(error),
                    // Not specific to the leave, retried without a budget
                    JobError::NetworkError | JobError::RateLimited { .. } => true,
                    // Retrying cannot succeed
                    JobError::NotFound
                    | JobError::GroupClosed
                    | JobError::Fatal(_)
                    | JobError::Domain(_)
                    | JobError::Blocked => false,
                    // A retry checks whether the proposal is still at the group's epoch
                    JobError::Recoverable(_) => {
                        self.number_of_attempts += 1;
                        self.number_of_attempts < MAX_RETRIES
                    }
                };
                // NotFound and GroupClosed mean the group is gone on the DS
                leave_rejected =
                    !retry_leave && !matches!(error, JobError::NotFound | JobError::GroupClosed);
                if leave_rejected {
                    warn!(
                        group_id = ?self.group.group_id(),
                        %error,
                        "DS rejected the leave, keeping the group"
                    );
                }
                info!(
                    group_id = ?self.group.group_id(),
                    %error,
                    retry_leave,
                    "Leave operation failed due to DS error,
                    proceeding with local post-processing"
                );
                TimeStamp::now()
            }
        };

        if let OperationType::SelfGroupKeyPackageUpload { .. } = &self.operation {
            // Mark the operation as waiting for the queue response as we only accept this operation
            // as done when we are getting an echo via the queue.
            self.mark_as_waiting_for_queue_response(db.write().await?)
                .await?;
            return Ok(Vec::new());
        }

        // If any of the following fails, something is very wrong.
        let messages = db
            .write()
            .await?
            .with_transaction(async |txn| {
                let Some(mut chat) =
                    Chat::load_by_group_id(&mut *txn, self.group.group_id()).await?
                else {
                    bail!("Chat not found for group: {:?}", self.group.group_id());
                };

                // Check if this chat operation is still pending for the chat. It might be, that it
                // was already processed and merged by the QS path. The queue handler is running
                // concurrently and might have acquired a transaction *before* this handler.
                if is_commit
                    && !PendingChatOperation::is_pending_for_chat(&mut *txn, chat.id()).await?
                {
                    return Ok(vec![]);
                }

                // Get the past members before merging the commit
                let past_members: Vec<_> = if is_delete || is_leave {
                    self.group.members().collect()
                } else {
                    Vec::new()
                };

                let group_messages = if is_commit {
                    let (mut group_messages, group_data) = self
                        .group
                        .merge_pending_commit(&mut *txn, None, ds_timestamp)
                        .await?;

                    if let Some(group_data) = group_data
                        && let (chat_title, _profile) =
                            group_data.into_parts(self.group.identity_link_wrapper_key())
                        && let Some(chat_title) = chat_title
                    {
                        let attributes = ChatAttributes::new(chat_title, new_chat_picture);
                        update_chat_attributes(
                            txn,
                            &mut chat,
                            &own_user_id,
                            attributes,
                            ds_timestamp,
                            &mut group_messages,
                        )
                        .await?;
                    }

                    group_messages
                } else if is_leave && !matches!(chat.status(), ChatStatus::Inactive(_)) {
                    // Post-process leave operation. No need to repeat this if
                    // it has already happened once (indicated by chat being
                    // inactive).

                    self.group.group_mut().room_state_change_role(
                        &own_user_id,
                        &own_user_id,
                        RoleIndex::Outsider,
                    )?;

                    vec![TimestampedMessage::system_message(
                        SystemMessage::Remove(Some(own_user_id.clone()), own_user_id),
                        ds_timestamp,
                    )]
                } else {
                    // A leave operation that has already been attempted once so
                    // post-processing has already happened and there is nothing
                    // more to do.
                    vec![]
                };
                // We drop the group messages if this is a delete operation for
                // an unconfirmed connection group.
                let group_messages = if is_delete && chat.is_unconfirmed() {
                    Vec::new()
                } else {
                    group_messages
                };

                // If the chat isn't already inactive (which can be the case for
                // leave operations that have already been processed), and this
                // is either a delete operation or a leave operation, set the
                // chat to inactive.
                if !matches!(chat.status(), ChatStatus::Inactive(_)) && (is_delete || is_leave) {
                    chat.set_status(&mut *txn, ChatStatus::inactive(past_members))
                        .await?;
                }

                let leave_done = is_leave && !retry_leave && !leave_rejected;
                if !leave_done {
                    let t_self_update_at = Some(ds_timestamp);
                    let pq_self_update_at = self.group.is_apq().then_some(ds_timestamp);
                    self.group
                        .group_mut()
                        .store_update(&mut *txn, t_self_update_at, pq_self_update_at)
                        .await?;
                }
                let messages =
                    CoreUser::store_new_messages(&mut *txn, chat.id(), group_messages).await?;

                // Our self-group commit was accepted: complete the pending
                // intent it asserted.
                Self::complete_self_group_intent(&self.operation, txn).await?;

                if leave_done {
                    // The DS holds our self-remove (or the group is gone there),
                    // so the group is of no further use. This also drops the
                    // pending operation.
                    handle_group_not_found_on_ds(txn, self.group.group_id()).await?;
                } else if !retry_leave {
                    Self::delete(txn, self.group.group_id()).await?;
                } else {
                    // A leave operation that the DS hasn't confirmed yet is
                    // retried later
                    let retry_due = *now + RETRY_INTERVAL;
                    self.update_retry_due_at(txn, retry_due).await?;
                }

                Ok(messages)
            })
            .await?;

        Ok(messages)
    }

    /// Creates and stores a PendingChatOperation for removing users.
    pub(super) async fn create_remove(
        txn: &mut WriteDbTransaction<'_>,
        signer: &UserSigningKey,
        chat_id: ChatId,
        target_users: Vec<UserId>,
    ) -> anyhow::Result<Self> {
        let chat = Chat::load(&mut *txn, &chat_id)
            .await?
            .with_context(|| format!("Can't find chat with id {chat_id}"))?;
        let group_id = chat.group_id();
        let mut group = Group::load_clean_verified(&mut *txn, group_id)
            .await?
            .with_context(|| format!("No group found for group ID {group_id:?}"))?;

        let own_id = signer.credential().user_id();

        // Room policy checks
        for target in &target_users {
            group.verify_role_change(own_id, target, RoleIndex::Outsider)?;
        }

        let operation_type = if group.is_apq() {
            let params = group
                .group_mut()
                .stage_apq_remove(&mut *txn, signer, target_users)
                .await?;
            OperationType::apq_other(params)
        } else {
            let params = group
                .group_mut()
                .stage_remove(&mut *txn, signer, target_users)
                .await?;
            OperationType::other(params)
        };

        let job = Self::new(group, operation_type);
        job.store(txn).await?;
        Ok(job)
    }

    pub(super) async fn create_leave(
        txn: &mut WriteDbTransaction<'_>,
        signer: &UserSigningKey,
        chat_id: ChatId,
    ) -> anyhow::Result<Self> {
        let chat = Chat::load(&mut *txn, &chat_id)
            .await?
            .with_context(|| format!("Can't find chat with id {chat_id}",))?;
        let group_id = chat.group_id();
        let mut group = Group::load_clean_verified(&mut *txn, group_id)
            .await?
            .with_context(|| format!("Can't find group with id {group_id:?}"))?;
        let own_id = signer.credential().user_id();
        group.verify_role_change(own_id, own_id, RoleIndex::Outsider)?;

        let params = group.group_mut().stage_leave_group(&mut *txn, signer)?;

        let job = Self::new(group, OperationType::Leave(Box::new(params)));
        job.store(txn).await?;
        Ok(job)
    }

    pub(super) async fn create_update(
        txn: &mut WriteDbTransaction<'_>,
        signer: &UserSigningKey,
        chat_id: ChatId,
        new_group_data: Option<GroupData>,
        new_chat_picture: Option<Vec<u8>>,
        derivation_epoch: DerivationEpoch,
        own_client_reference: &QsReference,
    ) -> anyhow::Result<Self> {
        Self::create_update_with_group_data(
            txn,
            signer,
            chat_id,
            new_group_data,
            new_chat_picture,
            derivation_epoch,
            own_client_reference,
        )
        .await
    }

    pub(crate) async fn create_apq_self_update(
        txn: &mut WriteDbTransaction<'_>,
        signer: &UserSigningKey,
        chat_id: ChatId,
        derivation_epoch: DerivationEpoch,
        own_client_reference: &QsReference,
    ) -> anyhow::Result<Self> {
        let mut group = Group::load_with_chat_id_clean_verified(&mut *txn, chat_id)
            .await?
            .with_context(|| format!("Can't find group with chat id {chat_id}"))?;
        let signer = OwnClientInfo::signer_for_group(&mut *txn, group.group_id(), signer).await?;
        let signer = signer.as_ref();
        let params = group
            .group_mut()
            .apq_update(txn, signer, None, derivation_epoch, own_client_reference)
            .await?;
        let job = Self::new(group, OperationType::apq_other(params));
        job.store(txn).await?;
        Ok(job)
    }

    /// Stages a self-group commit carrying the drained outbox and stores it as
    /// a pending chat operation.
    ///
    /// Takes the loaded self-group, because the caller has to check it for a
    /// pending commit itself to tell a transient one apart from a failure.
    pub(crate) async fn create_self_group_messages(
        txn: &mut WriteDbTransaction<'_>,
        signer: &SelfGroupSigningKey,
        mut group: VerifiedGroup,
        messages: Vec<SelfGroupMessage>,
    ) -> anyhow::Result<Self> {
        let params = group
            .group_mut()
            .stage_self_group_messages(txn, signer, messages.clone())
            .await?;

        let job = Self::new(
            group,
            OperationType::SelfGroupMessages {
                params: Box::new(params),
                messages,
            },
        );
        job.store(txn).await?;
        Ok(job)
    }

    /// Stages a self-group commit publishing token seeds and stores it as a
    /// pending chat operation.
    ///
    /// Takes the loaded self-group for the same reason
    /// [`Self::create_settings_update`] does.
    pub(crate) async fn create_token_seeds(
        txn: &mut WriteDbTransaction<'_>,
        signer: &SelfGroupSigningKey,
        mut group: VerifiedGroup,
        seeds: Vec<TokenSeed>,
    ) -> anyhow::Result<Self> {
        let params = group
            .group_mut()
            .stage_token_seeds(txn, signer, &seeds)
            .await?;

        let job = Self::new(
            group,
            OperationType::TokenSeeds {
                params: Box::new(params),
                seeds,
            },
        );
        job.store(txn).await?;
        Ok(job)
    }

    /// Stages a self-group commit removing the given devices' leaves.
    pub(crate) async fn create_remove_clients(
        txn: &mut WriteDbTransaction<'_>,
        client_ids: Vec<Uuid>,
    ) -> anyhow::Result<Self> {
        let mut self_group = SelfGroup::load(&mut *txn)
            .await?
            .context("failed to load self-group")?;

        let own_info = OwnClientInfo::load(&mut *txn).await?;
        let signer = own_info
            .self_group_signing_key
            .context("self-group signer was not initialized")?;

        // Room policy, keyed by client id rather than user id: all self-group
        // leaves share one user, so a user-keyed check could not tell them apart.
        for target in &client_ids {
            self_group.group().verify_role_change_identity(
                &RoomPolicyIdentity::Client(own_info.client_id),
                &RoomPolicyIdentity::Client(*target),
                RoleIndex::Outsider,
            )?;
        }

        let params = self_group
            .stage_apq_remove_clients(&mut *txn, &signer, client_ids)
            .await?;

        let job = Self::new(
            self_group.into_verified_group(),
            OperationType::SelfGroupRemove {
                params: Box::new(params),
            },
        );
        job.store(txn).await?;
        Ok(job)
    }

    /// Stages a self-group commit adding a newly linked device's leaf.
    ///
    /// The commit also carries the device's metadata entry, so the siblings
    /// learn it without a second commit advancing the epoch behind our back.
    pub(crate) async fn create_add_client(
        txn: &mut WriteDbTransaction<'_>,
        signer: &UserSigningKey,
        wai_key: &WelcomeAttributionInfoEarKey,
        key_package: ApqKeyPackage,
        device: LinkedDevice,
    ) -> anyhow::Result<Self> {
        let client_id = device.client_id;
        let own_info = OwnClientInfo::load(&mut *txn).await?;
        let self_group_id = own_info.self_group_id.context("no self group")?;
        let self_group_signer = own_info
            .self_group_signing_key
            .context("self-group signer was not initialized")?;

        let mut group = Group::load_clean_verified(&mut *txn, &self_group_id)
            .await?
            .context("self group not found")?;

        // Room policy is keyed on the client id, so reject a credential whose id
        // is already a member of the self group before staging the add.
        group.validate_self_group_add(
            key_package.t_key_package().leaf_node(),
            signer.credential(),
        )?;

        let user_profile_key = UserProfileKey::load_own(&mut *txn).await?;

        // Record the new device locally and let the add commit carry the
        // resulting snapshot.
        merge_device_entry_locally(&mut *txn, device).await?;
        let update = SettingsUpdate::collect(&mut *txn).await?;
        let settings_proposal = group
            .group_mut()
            .self_group_settings_proposal(txn, &update)
            .await?;

        let invitee = PreparedInvitee {
            add_info: ContactAddInfos {
                key_package: ContactKeyPackage::Apq(Box::new(key_package)),
                user_profile_key,
            },
            wai_key: wai_key.clone(),
            // Only used for its `user_id()`, which binds the profile-key
            // ciphertext. The new device shares our user id.
            user_credential: signer.credential().clone(),
        };
        // Sign the commit with the per-device self-group key, but sign the WAI
        // with the shared client key so the joiner can verify it against our
        // user credential.
        let params = group
            .group_mut()
            .stage_apq_invite(
                &mut *txn,
                LeafSigningKeyRef::SelfGroup(&self_group_signer),
                signer,
                vec![invitee],
                Some(settings_proposal),
            )
            .await?
            .map_err(|validation| anyhow!("self-group invite leaf validation: {validation:?}"))?;

        let job = Self::new(
            group,
            OperationType::SelfGroupAdd {
                params: Box::new(params),
                client_id: Some(client_id),
            },
        );
        job.store(txn).await?;
        Ok(job)
    }

    pub(crate) async fn create_update_with_group_data(
        txn: &mut WriteDbTransaction<'_>,
        signer: &UserSigningKey,
        chat_id: ChatId,
        new_group_data: Option<GroupData>,
        new_chat_picture: Option<Vec<u8>>,
        derivation_epoch: DerivationEpoch,
        own_client_reference: &QsReference,
    ) -> anyhow::Result<Self> {
        let mut group = Group::load_with_chat_id_clean_verified(&mut *txn, chat_id)
            .await?
            .with_context(|| format!("Can't find group with chat id {chat_id}"))?;

        let signer = OwnClientInfo::signer_for_group(&mut *txn, group.group_id(), signer).await?;
        let signer = signer.as_ref();

        // If there is a pending proposal, we have to do a full APQ update.
        let operation_type = if group.is_apq() && group.group().has_pending_proposals() {
            let params = group
                .group_mut()
                .apq_update(
                    &mut *txn,
                    signer,
                    new_group_data,
                    derivation_epoch,
                    own_client_reference,
                )
                .await?;
            OperationType::apq_other_with_picture(params, new_chat_picture)
        } else {
            let params = group
                .group_mut()
                .update(
                    &mut *txn,
                    signer,
                    new_group_data,
                    derivation_epoch,
                    own_client_reference,
                )
                .await?;
            OperationType::other_with_picture(params, new_chat_picture)
        };

        let job = Self::new(group, operation_type);
        job.store(txn).await?;

        Ok(job)
    }

    /// Creates and stores a PendingChatOperation for deleting a chat.
    ///
    /// The delete commit sets `tombstone`, see [`Group::stage_delete`].
    pub(crate) async fn create_delete(
        txn: &mut WriteDbTransaction<'_>,
        signer: &UserSigningKey,
        chat_id: ChatId,
        tombstone: Option<GroupTombstone>,
    ) -> anyhow::Result<Self> {
        let chat = Chat::load(&mut *txn, &chat_id)
            .await?
            .with_context(|| format!("Can't find chat with id {chat_id}"))?;

        let group_id = chat.group_id();
        let mut group = Group::load_clean_verified(&mut *txn, group_id)
            .await?
            .with_context(|| format!("Can't find group with id {group_id:?}"))?;
        let signer = OwnClientInfo::signer_for_group(&mut *txn, group_id, signer).await?;
        let signer = signer.as_ref();

        let operation_type = if group.is_apq() {
            let bundle = group
                .group_mut()
                .stage_apq_delete(&mut *txn, &signer, tombstone)
                .await?;
            OperationType::ApqDelete {
                commit: Box::new(bundle),
            }
        } else {
            let message = group
                .group_mut()
                .stage_delete(&mut *txn, &signer, tombstone)
                .await?;
            OperationType::Delete(Box::new(message))
        };
        let job = Self::new(group, operation_type);
        job.store(txn).await?;
        Ok(job)
    }

    pub(crate) async fn create_add(
        mut connection: impl WriteConnection,
        api_clients: &ApiClients,
        signer: &UserSigningKey,
        chat_id: ChatId,
        new_members: Vec<UserId>,
    ) -> Result<(Option<Self>, Vec<UserId>), JobError<ChatOperationError>> {
        // Load local data to prepare add operation
        let mut group = Group::load_verified_with_chat_id(&mut connection, chat_id)
            .await?
            .context("Can't find group for chat with id {chat_id:?}")?;

        // Bundle the per-invitee data (contact, user credential) before we
        // fetch the server-side add info, so that the parallel pieces stay
        // associated with the same user end-to-end.
        struct InviteeBuildup {
            contact: Contact,
            user_credential: UserCredential,
        }
        let mut buildups = Vec::with_capacity(new_members.len());
        for new_member in &new_members {
            let contact = Contact::load(&mut connection, new_member)
                .await?
                .with_context(|| format!("Can't find contact {new_member:?}"))?;
            let user_credential =
                StorableUserCredential::load_by_user_id(&mut connection, new_member)
                    .await?
                    .map(UserCredential::from)
                    .with_context(|| {
                        format!("Can't find user credential for contact {new_member:?}")
                    })?;
            buildups.push(InviteeBuildup {
                contact,
                user_credential,
            });
        }

        // Fetch add infos from the server and produce one PreparedInvitee per
        // entry so the staging API doesn't need parallel vectors. Candidates
        // whose key package is not compatible with the group are left out of
        // the commit and reported back.
        let mut invitees = Vec::with_capacity(buildups.len());
        let mut users_not_added = Vec::new();
        for InviteeBuildup {
            contact,
            user_credential,
        } in buildups
        {
            let wai_key = contact.wai_ear_key().clone();
            let add_info = contact
                .fetch_add_infos(&mut connection, api_clients, group.is_apq())
                .await?;
            if let Err(incompatibility) = group
                .group()
                .check_invitee_compatibility(&add_info.key_package)?
            {
                warn!(
                    user_id = ?user_credential.user_id(),
                    %incompatibility,
                    "Leaving incompatible user out of the add operation"
                );
                users_not_added.push(user_credential.user_id().clone());
                continue;
            }
            invitees.push(PreparedInvitee {
                add_info,
                wai_key,
                user_credential,
            });
        }

        if invitees.is_empty() {
            return Ok((None, users_not_added));
        }

        let job = connection
            .with_transaction(async |txn| {
                let own_id = signer.credential().user_id();

                // Room policy check (doesn't apply changes to room state yet)
                for invitee in &invitees {
                    let target = invitee.user_credential.user_id();
                    group.verify_role_change(own_id, target, RoleIndex::Regular)?;
                }

                // Adds new member and stages commit
                let operation_type = if !group.is_apq() {
                    let params = group
                        .group_mut()
                        .stage_invite(&mut *txn, signer, invitees)
                        .await?
                        // Check if we got a leaf node validation error which is domain specific and should
                        // be propagated to the user.
                        .map_err(|validation| {
                            JobError::domain(ChatOperationError::from(validation))
                        })?;
                    OperationType::other(params)
                } else {
                    let params = group
                        .group_mut()
                        .stage_apq_invite(
                            &mut *txn,
                            LeafSigningKeyRef::User(signer),
                            signer,
                            invitees,
                            None,
                        )
                        .await?
                        // Check if we got a leaf node validation error which is domain specific and should
                        // be propagated to the user.
                        .map_err(|validation| {
                            JobError::domain(ChatOperationError::from(validation))
                        })?;
                    OperationType::apq_other(params)
                };

                // Create PendingChatOperation job
                let pending_chat_operation = PendingChatOperation::new(group, operation_type);
                pending_chat_operation.store(txn).await?;

                Ok::<_, JobError<ChatOperationError>>(pending_chat_operation)
            })
            .await?;

        Ok((Some(job), users_not_added))
    }

    pub(crate) async fn create_self_group_key_package_upload(
        mut txn: &mut WriteDbTransaction<'_>,
        params: ApqGroupOperationParamsOut,
        batch_id: KeyPackageBatchId,
        plain_refs: Vec<KeyPackageRef>,
        apq_refs: Vec<KeyPackageRef>,
    ) -> anyhow::Result<Self> {
        let own_client_info = OwnClientInfo::load(&mut txn).await?;
        let group_id = own_client_info
            .self_group_id
            .context("Self-group not found")?;
        let group = Group::load_verified(&mut txn, &group_id)
            .await?
            .context("Self-group not found")?;

        let operation_type =
            OperationType::self_group_key_package_upload(params, batch_id, plain_refs, apq_refs);

        let job = Self::new(group, operation_type);
        job.store(txn).await?;
        Ok(job)
    }

    /// Deletes this job after a foreign commit superseded it: its own staged
    /// commit is dead at the DS, so its side effects must not be applied.
    ///
    /// For a self-group key package upload this also sweeps the batch's
    /// generated key packages: their refs exist only in this job's row, so
    /// they become orphans the moment the row is gone.
    pub(crate) async fn discard(
        txn: &mut WriteDbTransaction<'_>,
        group_id: &GroupId,
        operation: &OperationType,
    ) -> anyhow::Result<()> {
        Self::delete(&mut *txn, group_id).await?;
        if matches!(operation, OperationType::SelfGroupKeyPackageUpload { .. }) {
            delete_orphaned_key_packages(txn).await?;
        }
        Ok(())
    }

    /// The new chat picture of the pending update of the group.
    ///
    /// `None` if there is no pending update. `Some(None)` if the update removes
    /// the picture.
    pub(crate) async fn load_new_chat_picture(
        txn: &mut WriteDbTransaction<'_>,
        group_id: &GroupId,
    ) -> anyhow::Result<Option<Option<Vec<u8>>>> {
        let Some(operation) = Self::load_operation_by_group_id(txn, group_id).await? else {
            return Ok(None);
        };
        Ok(match operation {
            OperationType::Other {
                new_chat_picture, ..
            }
            | OperationType::ApqOther {
                new_chat_picture, ..
            } => Some(new_chat_picture),
            _ => None,
        })
    }

    /// Completes the pending job after the queue proved that our own commit
    /// on `group_id` was accepted by the DS.
    ///
    /// `key_package_batch` is the batch id carried by the `DsCommitResponse`,
    /// which the DS extracted from the confirmed commit's SafeAAD. For
    /// regular operations this just deletes the job. For a self-group key
    /// package upload it decides the fate of the batch: the QS promote ran
    /// atomically with the enqueue of the response, so a batch id matching
    /// the job proves the job's batch is live. A missing or mismatched batch
    /// id carries no proof the promote ran (the DS confirmed some other
    /// commit, or local state forked); the job is abandoned without touching
    /// liveness.
    pub(crate) async fn complete_own_commit(
        txn: &mut WriteDbTransaction<'_>,
        group_id: &GroupId,
        key_package_batch: Option<&KeyPackageBatchId>,
    ) -> anyhow::Result<()> {
        let Some(operation) = Self::load_operation_by_group_id(&mut *txn, group_id).await? else {
            return Ok(());
        };
        match &operation {
            OperationType::SelfGroupKeyPackageUpload {
                batch_id,
                plain_refs,
                apq_refs,
                ..
            } => {
                if key_package_batch == Some(batch_id) {
                    Self::confirm_self_group_key_package_upload(
                        txn, group_id, plain_refs, apq_refs,
                    )
                    .await?;
                } else {
                    error!(
                        ?group_id,
                        "Own self-group commit does not carry the pending upload; abandoning job"
                    );
                    Self::abandon_self_group_key_package_upload(txn, group_id).await?;
                }
            }
            _ => {
                Self::delete(txn, group_id).await?;
            }
        }
        Ok(())
    }

    /// Gives up the parked delete of the group, so it is never sent. Any other
    /// parked operation of the group stays.
    pub(crate) async fn abandon_delete(
        txn: &mut WriteDbTransaction<'_>,
        group_id: &GroupId,
    ) -> anyhow::Result<()> {
        let Some(operation) = Self::load_operation_by_group_id(&mut *txn, group_id).await? else {
            return Ok(());
        };
        if !operation.is_delete() {
            return Ok(());
        }
        let mut group = Group::load_verified(&mut *txn, group_id)
            .await?
            .with_context(|| format!("Can't find group of pending delete: {group_id:?}"))?;
        group.group_mut().discard_pending_commit(&mut *txn).await?;
        Self::delete(txn, group_id).await?;
        Ok(())
    }

    /// Confirms a pending self-group key package upload.
    ///
    /// Given refs are marked as live. The pending job for the group is deleted. Additionally,
    /// removes orphaned key packages.
    pub(crate) async fn confirm_self_group_key_package_upload(
        txn: &mut WriteDbTransaction<'_>,
        group_id: &GroupId,
        plain_refs: &[KeyPackageRef],
        apq_refs: &[KeyPackageRef],
    ) -> anyhow::Result<()> {
        mark_key_packages_as_live(txn, plain_refs, false).await?;
        mark_key_packages_as_live(txn, apq_refs, true).await?;
        delete_orphaned_key_packages(&mut *txn).await?;
        Self::delete(txn, group_id).await?;
        Ok(())
    }

    /// Abandons a pending self-group key package upload.
    ///
    /// The pending job for the group is deleted. Additionally, removes orphaned key packages.
    ///
    /// Idempotent: a missing job is a no-op.
    pub(crate) async fn abandon_self_group_key_package_upload(
        txn: &mut WriteDbTransaction<'_>,
        group_id: &GroupId,
    ) -> anyhow::Result<()> {
        Self::delete(&mut *txn, group_id).await?;
        delete_orphaned_key_packages(txn).await?;
        Ok(())
    }
}

mod persistence {
    use aircommon::codec::{BlobDecoded, BlobEncoded};
    use thiserror::Error;
    use uuid::Uuid;

    use crate::db::access::{ReadConnection, WriteConnection, WriteDbTransaction};

    use super::*;

    #[derive(Debug, Error)]
    #[error("Invalid PendingChatOperationStatus: {actual}")]
    pub struct PendingChatOperationStatusError {
        pub actual: String,
    }

    const READY_TO_RETRY: &str = "ready_to_retry";
    const WAITING_FOR_QUEUE_RESPONSE: &str = "waiting_for_queue_response";

    impl sqlx::Encode<'_, sqlx::Sqlite> for OperationType {
        fn encode_by_ref(
            &self,
            buf: &mut <sqlx::Sqlite as sqlx::Database>::ArgumentBuffer,
        ) -> Result<sqlx::encode::IsNull, sqlx::error::BoxDynError> {
            let s = self.to_string();
            <String as sqlx::Encode<sqlx::Sqlite>>::encode_by_ref(&s, buf)
        }
    }

    impl std::fmt::Display for PendingChatOperationStatus {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            match self {
                PendingChatOperationStatus::ReadyToRetry => write!(f, "{}", READY_TO_RETRY),
                PendingChatOperationStatus::WaitingForQueueResponse => {
                    write!(f, "{}", WAITING_FOR_QUEUE_RESPONSE)
                }
            }
        }
    }

    impl sqlx::Type<sqlx::Sqlite> for PendingChatOperationStatus {
        fn type_info() -> sqlx::sqlite::SqliteTypeInfo {
            <String as sqlx::Type<sqlx::Sqlite>>::type_info()
        }
    }

    impl sqlx::Decode<'_, sqlx::Sqlite> for PendingChatOperationStatus {
        fn decode(
            value: <sqlx::Sqlite as sqlx::Database>::ValueRef<'_>,
        ) -> Result<Self, sqlx::error::BoxDynError> {
            let s = <String as sqlx::Decode<sqlx::Sqlite>>::decode(value)?;
            match s.as_str() {
                READY_TO_RETRY => Ok(PendingChatOperationStatus::ReadyToRetry),
                WAITING_FOR_QUEUE_RESPONSE => {
                    Ok(PendingChatOperationStatus::WaitingForQueueResponse)
                }
                s => {
                    let e = PendingChatOperationStatusError {
                        actual: s.to_string(),
                    };
                    Err(Box::new(e) as _)
                }
            }
        }
    }

    impl sqlx::Encode<'_, sqlx::Sqlite> for PendingChatOperationStatus {
        fn encode_by_ref(
            &self,
            buf: &mut <sqlx::Sqlite as sqlx::Database>::ArgumentBuffer,
        ) -> Result<sqlx::encode::IsNull, sqlx::error::BoxDynError> {
            let s = self.to_string();
            <String as sqlx::Encode<sqlx::Sqlite>>::encode_by_ref(&s, buf)
        }
    }

    struct SqlPendingChatOperation {
        group_id: Vec<u8>,
        operation_data: BlobDecoded<OperationType>,
        retry_due_at: Option<DateTime<Utc>>,
        request_status: PendingChatOperationStatus,
        number_of_attempts: i64,
    }

    impl SqlPendingChatOperation {
        async fn with_loaded_group(
            self,
            connection: impl ReadConnection,
        ) -> sqlx::Result<PendingChatOperation> {
            let group_id = GroupId::from_slice(&self.group_id);
            let group = Group::load_verified(connection, &group_id)
                .await?
                // This shouldn't happen, as the pending operation references an
                // existing group inside the database.
                .ok_or(sqlx::Error::RowNotFound)?;
            Ok(PendingChatOperation {
                group,
                operation: self.operation_data.0,
                retry_due_at: self.retry_due_at,
                status: self.request_status,
                number_of_attempts: self.number_of_attempts as u32,
            })
        }
    }

    impl PendingChatOperation {
        pub(crate) async fn store(&self, mut connection: impl WriteConnection) -> sqlx::Result<()> {
            let operation_data = BlobEncoded(&self.operation);
            let group_id = self.group.group_id().as_slice();
            let operation_string = self.operation.to_string();
            // Store the pending operation in the database.
            query!(
                "INSERT INTO pending_chat_operation
                (group_id, operation_type, operation_data, retry_due_at, request_status)
                VALUES (?, ?, ?, ?, ?)",
                group_id,
                operation_string,
                operation_data as _,
                self.retry_due_at,
                PendingChatOperationStatus::ReadyToRetry as _
            )
            .execute(connection.as_mut())
            .await?;

            Ok(())
        }

        pub(super) async fn update_retry_due_at(
            &mut self,
            mut connection: impl WriteConnection,
            retry_due: DateTime<Utc>,
        ) -> sqlx::Result<()> {
            let group_id = self.group.group_id().as_slice();
            let number_of_attempts_i64 = self.number_of_attempts as i64;
            // Update the retry due timestamp in the database and increase number_of_attempts.
            query!(
                "UPDATE pending_chat_operation
                SET retry_due_at = ?, number_of_attempts = ?
                WHERE group_id = ?",
                retry_due,
                number_of_attempts_i64,
                group_id
            )
            .execute(connection.as_mut())
            .await?;

            self.retry_due_at = Some(retry_due);

            Ok(())
        }

        pub(super) async fn mark_as_waiting_for_queue_response(
            &self,
            mut connection: impl WriteConnection,
        ) -> sqlx::Result<()> {
            let group_id = self.group.group_id().as_slice();
            query!(
                "UPDATE pending_chat_operation SET request_status = ? WHERE group_id = ?",
                PendingChatOperationStatus::WaitingForQueueResponse as _,
                group_id
            )
            .execute(connection.as_mut())
            .await?;

            Ok(())
        }

        /// Loads only the operation data without the group data.
        pub(crate) async fn load_operation_by_group_id(
            mut connection: impl ReadConnection,
            group_id: &GroupId,
        ) -> sqlx::Result<Option<OperationType>> {
            let group_id = group_id.as_slice();
            query_scalar!(
                r#"SELECT
                    operation_data AS "operation_data: BlobDecoded<OperationType>"
                FROM pending_chat_operation
                WHERE group_id = ?"#,
                group_id
            )
            .fetch_optional(connection.as_mut())
            .await
            .map(|op| op.map(|op| op.0))
        }

        /// Loads pending chat operation by group id including the full group state.
        ///
        /// Use [`Self::load_operation_by_group_id`] if only the operation is needed.
        #[cfg(any(test, feature = "test_utils"))]
        pub(crate) async fn load_by_group_id(
            mut connection: impl ReadConnection,
            group_id: &GroupId,
        ) -> sqlx::Result<Option<Self>> {
            let group_id = group_id.as_slice();
            let sql_pending_operation = query_as!(
                SqlPendingChatOperation,
                r#"SELECT
                    group_id,
                    operation_data AS "operation_data: _",
                    retry_due_at AS "retry_due_at: _",
                    request_status AS "request_status: _",
                    number_of_attempts
                FROM pending_chat_operation
                WHERE group_id = ?"#,
                group_id
            )
            .fetch_optional(connection.as_mut())
            .await?;

            let Some(sql_pending_operation) = sql_pending_operation else {
                return Ok(None);
            };

            sql_pending_operation
                .with_loaded_group(connection)
                .await
                .map(Some)
        }

        pub(crate) async fn load(
            mut connection: impl ReadConnection,
            chat_id: &ChatId,
        ) -> sqlx::Result<Option<Self>> {
            // Get the group id from the chat table and then load the pending operation.
            let sql_pending_operation = query_as!(
                SqlPendingChatOperation,
                r#"SELECT
                    pco.group_id,
                    pco.operation_data AS "operation_data: _",
                    pco.retry_due_at AS "retry_due_at: _",
                    pco.request_status AS "request_status: _",
                    pco.number_of_attempts
                FROM pending_chat_operation pco
                JOIN chat c ON pco.group_id = c.group_id
                WHERE c.chat_id = ?"#,
                chat_id
            )
            .fetch_optional(connection.as_mut())
            .await?;

            let Some(sql_pending_operation) = sql_pending_operation else {
                return Ok(None);
            };

            sql_pending_operation
                .with_loaded_group(connection)
                .await
                .map(Some)
        }

        pub(crate) async fn is_pending_for_chat(
            mut connection: impl ReadConnection,
            chat_id: ChatId,
        ) -> sqlx::Result<bool> {
            let record = query!(
                "SELECT EXISTS(SELECT 1
            FROM pending_chat_operation pco
            JOIN chat c ON pco.group_id = c.group_id
            WHERE c.chat_id = ? LIMIT 1) AS row_exists",
                chat_id,
            )
            .fetch_one(connection.as_mut())
            .await?;
            Ok(record.row_exists == 1)
        }

        pub(crate) async fn is_pending_for_group(
            mut connection: impl ReadConnection,
            group_id: &GroupId,
        ) -> sqlx::Result<bool> {
            let group_id = group_id.as_slice();
            let record = query!(
                r#"
                    SELECT EXISTS(SELECT 1
                    FROM pending_chat_operation
                    WHERE group_id = ?) AS row_exists
                "#,
                group_id,
            )
            .fetch_one(connection.as_mut())
            .await?;
            Ok(record.row_exists == 1)
        }

        /// Dequeue a PendingChatOperation for retry by the OutboundService.
        pub(crate) async fn dequeue(
            txn: &mut WriteDbTransaction<'_>,
            task_id: Uuid,
            now: DateTime<Utc>,
        ) -> anyhow::Result<Option<Self>> {
            let Some(group_id) = query_scalar!(
                r#"
                SELECT group_id
                FROM pending_chat_operation
                WHERE (locked_by IS NULL OR locked_by != ?1)
                    AND request_status = ?2
                    AND retry_due_at <= ?3
                LIMIT 1
                "#,
                task_id,
                PendingChatOperationStatus::ReadyToRetry as _,
                now
            )
            .fetch_optional(txn.as_mut())
            .await?
            else {
                return Ok(None);
            };

            let Some(sql_pending_operation) = query_as!(
                SqlPendingChatOperation,
                r#"UPDATE pending_chat_operation
                    SET locked_by = ?2
                    WHERE group_id = ?1
                RETURNING
                    group_id,
                    operation_data AS "operation_data: _",
                    retry_due_at AS "retry_due_at: _",
                    request_status AS "request_status: _",
                    number_of_attempts
                "#,
                group_id,
                task_id,
            )
            .fetch_optional(txn.as_mut())
            .await?
            else {
                return Ok(None);
            };

            let pending_operation = sql_pending_operation.with_loaded_group(txn).await?;

            Ok(Some(pending_operation))
        }

        pub(crate) async fn delete(
            mut connection: impl WriteConnection,
            group_id: &GroupId,
        ) -> sqlx::Result<()> {
            let group_id = group_id.as_slice();
            // Delete the pending operation from the database.
            query!(
                "DELETE FROM pending_chat_operation WHERE group_id = ?",
                group_id
            )
            .execute(connection.as_mut())
            .await?;
            Ok(())
        }
    }
}

#[cfg(any(test, feature = "test_utils"))]
pub mod test_utils {
    use crate::db::access::ReadConnection;

    use super::*;

    pub struct PendingChatOperationInfo {
        pub operation_type: String,
        pub request_status: String,
        pub number_of_attempts: u32,
    }

    impl PendingChatOperationInfo {
        pub(crate) async fn load(
            connection: impl ReadConnection,
            chat_id: &ChatId,
        ) -> anyhow::Result<Option<Self>> {
            let pco = PendingChatOperation::load(connection, chat_id)
                .await?
                .map(|pco| PendingChatOperationInfo {
                    operation_type: pco.operation.to_string(),
                    request_status: pco.status.to_string(),
                    number_of_attempts: pco.number_of_attempts,
                });

            Ok(pco)
        }

        pub(crate) async fn load_by_group_id(
            connection: impl ReadConnection,
            group_id: &GroupId,
        ) -> anyhow::Result<Option<Self>> {
            let pco = PendingChatOperation::load_by_group_id(connection, group_id)
                .await?
                .map(|pco| PendingChatOperationInfo {
                    operation_type: pco.operation.to_string(),
                    request_status: pco.status.to_string(),
                    number_of_attempts: pco.number_of_attempts,
                });

            Ok(pco)
        }
    }

    impl PendingChatOperation {
        /// Serialized bytes of the staged commit's MLS message. Feed this
        /// back through the QS processing path (as a replayed or stale
        /// delivery would arrive) to exercise the `OwnPendingCommit` merge
        /// path.
        pub(crate) fn staged_commit_message_bytes(&self) -> anyhow::Result<Vec<u8>> {
            use openmls::prelude::tls_codec::Serialize as _;
            let commit = match &self.operation {
                OperationType::Other { params, .. } => &params.commit,
                OperationType::Delete(params) => &params.commit,
                _ => bail!("not a plain MLS operation carrying a commit"),
            };
            Ok(commit.mls_message().tls_serialize_detached()?)
        }

        /// Corrupts the persisted batch id of a self-group key package upload
        /// job by bumping its generation, so the batch id delivered in the
        /// `DsCommitResponse` no longer matches the job. Simulates a state
        /// fork between the job and the commit the DS accepted.
        pub(crate) async fn corrupt_self_group_upload_batch_id(
            txn: &mut WriteDbTransaction<'_>,
            group_id: &GroupId,
        ) -> anyhow::Result<()> {
            use aircommon::codec::BlobEncoded;

            let mut job = Self::load_by_group_id(&mut *txn, group_id)
                .await?
                .context("no pending operation")?;
            let OperationType::SelfGroupKeyPackageUpload { batch_id, .. } = &mut job.operation
            else {
                bail!("not a self-group key package upload");
            };
            batch_id.generation = batch_id.generation.wrapping_add(1);

            let operation_data = BlobEncoded(&job.operation);
            let group_id = group_id.as_slice();
            sqlx::query(
                "UPDATE pending_chat_operation SET operation_data = ?1 WHERE group_id = ?2",
            )
            .bind(operation_data)
            .bind(group_id)
            .execute(txn.as_mut())
            .await?;
            Ok(())
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use aircommon::credentials::test_utils::random_user_signing_key;

    use std::collections::HashSet;

    use aircommon::{
        credentials::{
            keys::{LeafSigningKeyRef, SelfGroupSigningKey, UserSigningKey},
            test_utils::create_test_credentials,
        },
        crypto::aead::keys::IdentityLinkWrapperKey,
        identifiers::{QsClientId, QsUserId, QualifiedGroupId, UserId},
    };
    use airprotos::client::{
        app_data::{ClientAppData, GroupAppData},
        component::GroupTombstone,
    };
    use chrono::{Duration, TimeZone, Utc};
    use openmls::{group::GroupContext, prelude::Extensions};
    use uuid::Uuid;

    use crate::{
        ChatAttributes, EventMessage, Message,
        clients::{own_client_info::OwnClientInfo, user_settings::ReadReceiptsSetting},
        db::access::DbAccess,
        groups::NewGroupContext,
        utils::{persistence::open_db_in_memory, random_client_reference},
    };

    use super::*;

    /// Builds a single-member APQ self-group with a pending settings-update
    /// operation, stored in the database.
    async fn setup_self_group_settings_op()
    -> anyhow::Result<(DbAccess, PendingChatOperation, SelfGroupSigningKey)> {
        let pool = DbAccess::for_tests(open_db_in_memory().await?);
        let user_id = UserId::random("example.com".parse()?);
        let signing_key =
            SelfGroupSigningKey::generate(Uuid::new_v4(), &random_user_signing_key())?;
        let leaf_signer = LeafSigningKeyRef::SelfGroup(&signing_key);

        let mut connection = pool.write().await?;
        let job = connection
            .with_transaction(async |txn| -> anyhow::Result<_> {
                // Loading a group resolves the owner's identity, which requires an
                // own_client_info row.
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
                let mut group = VerifiedGroup::new_for_test(group);

                let update = SettingsUpdate {
                    send_read_receipts: Some(true),
                    ..Default::default()
                };
                let messages = vec![SelfGroupMessage::SettingsUpdate(update)];
                let params = group
                    .group_mut()
                    .stage_self_group_messages(txn, &signing_key, messages.clone())
                    .await?;

                let job = PendingChatOperation::new(
                    group,
                    OperationType::SelfGroupMessages {
                        params: Box::new(params),
                        messages,
                    },
                );
                job.store(txn).await?;
                Ok(job)
            })
            .await?;

        Ok((pool, job, signing_key))
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn stale_clean_up_keeps_the_settings_intent() -> anyhow::Result<()> {
        let (pool, mut pending, _signer) = setup_self_group_settings_op().await?;
        let group_id = pending.group.group_id().clone();

        let mut connection = pool.write().await?;
        connection
            .with_transaction(async |txn| -> anyhow::Result<()> {
                // Record the local change the staged commit carries, so there
                // is an intent a rollback could destroy.
                SettingChanges::record(txn, &ReadReceiptsSetting(true)).await?;
                assert!(SettingChanges::has_pending(&mut *txn).await?);

                pending.clean_up_in_transaction(txn, None).await?;

                assert!(
                    PendingChatOperation::load_by_group_id(&mut *txn, &group_id)
                        .await?
                        .is_none()
                );
                assert!(pending.group.mls_group().pending_commit().is_none());
                assert!(
                    SettingChanges::has_pending(&mut *txn).await?,
                    "a stale clean up must keep the setting change parked"
                );
                Ok(())
            })
            .await
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn fatal_clean_up_rolls_back_the_settings_intent() -> anyhow::Result<()> {
        let (pool, mut pending, _signer) = setup_self_group_settings_op().await?;
        let group_id = pending.group.group_id().clone();

        let mut connection = pool.write().await?;
        connection
            .with_transaction(async |txn| -> anyhow::Result<()> {
                SettingChanges::record(txn, &ReadReceiptsSetting(true)).await?;
                assert!(SettingChanges::has_pending(&mut *txn).await?);

                pending
                    .clean_up_in_transaction(txn, Some(DeviceLinkFailure::Rejected))
                    .await?;

                assert!(
                    PendingChatOperation::load_by_group_id(&mut *txn, &group_id)
                        .await?
                        .is_none()
                );
                assert!(pending.group.mls_group().pending_commit().is_none());
                assert!(
                    !SettingChanges::has_pending(&mut *txn).await?,
                    "a fatal clean up must drop the setting change"
                );
                Ok(())
            })
            .await
    }

    /// Any incoming commit deletes a pending settings operation, parked or
    /// not, and discards our local pending commit. Its staged params are stale
    /// after the epoch moved; the pending [`SettingChanges`] survive and the
    /// outbound service re-issues a fresh commit from them.
    #[tokio::test(flavor = "multi_thread")]
    async fn discard_deletes_settings_op() -> anyhow::Result<()> {
        let (pool, mut pending, _signer) = setup_self_group_settings_op().await?;
        let group_id = pending.group.group_id().clone();

        // A throwaway staged commit. The discard ignores its contents, so any
        // staged commit works.
        let (_src_pool, src, _src_signer) = setup_self_group_settings_op().await?;
        let staged = src
            .group
            .mls_group()
            .pending_commit()
            .expect("staged commit");

        let mut connection = pool.write().await?;
        connection
            .with_transaction(async |txn| -> anyhow::Result<()> {
                // Park the op as a wrong-epoch rejection would.
                pending
                    .mark_as_waiting_for_queue_response(&mut *txn)
                    .await?;

                pending
                    .group
                    .group_mut()
                    .discard_pending_commit_and_operations(txn, &group_id, staged)
                    .await?;

                assert!(
                    PendingChatOperation::load_by_group_id(&mut *txn, &group_id)
                        .await?
                        .is_none(),
                    "settings op should be deleted when any commit comes in"
                );
                assert!(pending.group.mls_group().pending_commit().is_none());
                Ok(())
            })
            .await?;

        Ok(())
    }

    /// Creates a self group whose creator leaf carries
    /// `creator_client_reference` and stages an APQ self-update with
    /// `own_client_reference`.
    async fn stage_self_group_update(
        self_group_signing_key: &SelfGroupSigningKey,
        creator_client_reference: Option<&QsReference>,
        own_client_reference: &QsReference,
    ) -> anyhow::Result<VerifiedGroup> {
        let pool = DbAccess::for_tests(open_db_in_memory().await?);
        let user_id = UserId::random("example.com".parse()?);
        let (_as_key, user_signing_key) = create_test_credentials(user_id.clone());
        let leaf_signer = LeafSigningKeyRef::SelfGroup(self_group_signing_key);

        let mut connection = pool.write().await?;
        connection
            .with_transaction(async |txn| -> anyhow::Result<_> {
                let t_group_id = GroupId::from(QualifiedGroupId::new(
                    Uuid::new_v4(),
                    "example.com".parse()?,
                ));
                let pq_group_id = GroupId::from(QualifiedGroupId::new(
                    Uuid::new_v4(),
                    "example.com".parse()?,
                ));
                OwnClientInfo {
                    qs_user_id: QsUserId::random(),
                    qs_client_id: QsClientId::random(&mut rand::rng()),
                    user_id: user_id.clone(),
                    client_id: Uuid::new_v4(),
                    self_group_id: Some(t_group_id.clone()),
                    self_group_signing_key: Some(self_group_signing_key.clone()),
                }
                .store(&mut *txn)
                .await?;
                let (group, _params) = Group::create_apq_group(
                    &mut *txn,
                    leaf_signer,
                    user_id.clone(),
                    IdentityLinkWrapperKey::random()?,
                    t_group_id.clone(),
                    pq_group_id,
                    NewGroupContext::SelfGroup(GroupData::empty()),
                    None,
                    creator_client_reference,
                )?;
                group.store(&mut *txn).await?;
                let chat =
                    Chat::new_group_chat(t_group_id, ChatAttributes::new("Notes".to_owned(), None));
                chat.store(&mut *txn).await?;

                let job = PendingChatOperation::create_apq_self_update(
                    txn,
                    &user_signing_key,
                    chat.id(),
                    DerivationEpoch::Keep,
                    own_client_reference,
                )
                .await?;

                Ok(job.group)
            })
            .await
    }

    fn update_path_leaf(group: &Group) -> anyhow::Result<openmls::prelude::LeafNode> {
        let staged = group
            .mls_group()
            .pending_commit()
            .context("no staged commit")?;
        let leaf = staged
            .update_path_leaf_node()
            .context("no update path leaf")?;
        Ok(leaf.clone())
    }

    fn leaf_client_reference(leaf: &openmls::prelude::LeafNode) -> Option<QsReference> {
        aircommon::mls_group_config::leaf_client_reference(leaf)?
            .decode()
            .ok()
    }

    /// A self-update staged in the self group keeps the self-group credential
    /// type in the leaf capabilities and the per-device leaf signature key, even
    /// though the caller passes the user signing key.
    #[tokio::test(flavor = "multi_thread")]
    async fn self_update_in_self_group_keeps_self_group_leaf() -> anyhow::Result<()> {
        use aircommon::credentials::SELF_GROUP_CREDENTIAL_TYPE;
        use openmls::prelude::{CredentialType, SignaturePublicKey};

        let self_group_signing_key =
            SelfGroupSigningKey::generate(Uuid::new_v4(), &random_user_signing_key())?;
        let client_reference = random_client_reference();
        let group = stage_self_group_update(
            &self_group_signing_key,
            Some(&client_reference),
            &client_reference,
        )
        .await?;
        let leaf = update_path_leaf(&group)?;

        assert!(
            leaf.capabilities()
                .credentials()
                .contains(&CredentialType::Other(SELF_GROUP_CREDENTIAL_TYPE)),
            "self-group leaf must keep the self-group credential type in its capabilities"
        );
        assert_eq!(
            leaf.signature_key(),
            &SignaturePublicKey::from(self_group_signing_key.verifying_key().clone()),
            "self-group leaf must keep the per-device signature key"
        );
        Ok(())
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn self_update_in_self_group_adds_missing_client_reference() -> anyhow::Result<()> {
        let self_group_signing_key =
            SelfGroupSigningKey::generate(Uuid::new_v4(), &random_user_signing_key())?;
        let own_client_reference = random_client_reference();
        let group =
            stage_self_group_update(&self_group_signing_key, None, &own_client_reference).await?;

        assert_eq!(
            leaf_client_reference(&update_path_leaf(&group)?),
            Some(own_client_reference.clone())
        );
        // The repair changes the references. The commit therefore signs them.
        assert_eq!(
            group.client_references_to_sign(false)?,
            Some(HashSet::from([own_client_reference]))
        );
        Ok(())
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn self_update_in_self_group_keeps_existing_client_reference() -> anyhow::Result<()> {
        let self_group_signing_key =
            SelfGroupSigningKey::generate(Uuid::new_v4(), &random_user_signing_key())?;
        let creator_client_reference = random_client_reference();
        let group = stage_self_group_update(
            &self_group_signing_key,
            Some(&creator_client_reference),
            &random_client_reference(),
        )
        .await?;

        assert_eq!(
            leaf_client_reference(&update_path_leaf(&group)?),
            Some(creator_client_reference.clone())
        );
        assert_eq!(group.client_references_to_sign(false)?, None);
        assert_eq!(
            group.client_references_to_sign(true)?,
            Some(HashSet::from([creator_client_reference]))
        );
        Ok(())
    }

    /// Builds a single-member APQ self group owned by a fresh client, with the
    /// own client info and own user profile key the self-group paths expect.
    pub(crate) async fn setup_self_group() -> anyhow::Result<(DbAccess, UserSigningKey, GroupId)> {
        let pool = DbAccess::for_tests(open_db_in_memory().await?);
        let user_id = UserId::random("example.com".parse()?);
        let (_as_key, user_signing_key) = create_test_credentials(user_id.clone());
        let self_group_signing_key =
            SelfGroupSigningKey::generate(Uuid::new_v4(), &user_signing_key)?;
        let leaf_signer = LeafSigningKeyRef::SelfGroup(&self_group_signing_key);

        let t_group_id = GroupId::from(QualifiedGroupId::new(
            Uuid::new_v4(),
            "example.com".parse()?,
        ));
        let pq_group_id = GroupId::from(QualifiedGroupId::new(
            Uuid::new_v4(),
            "example.com".parse()?,
        ));

        let mut connection = pool.write().await?;
        connection
            .with_transaction(async |txn| -> anyhow::Result<()> {
                OwnClientInfo {
                    qs_user_id: QsUserId::random(),
                    qs_client_id: QsClientId::random(&mut rand::rng()),
                    user_id: user_id.clone(),
                    client_id: self_group_signing_key.credential().client_id(),
                    self_group_id: Some(t_group_id.clone()),
                    self_group_signing_key: Some(self_group_signing_key.clone()),
                }
                .store(&mut *txn)
                .await?;

                let (group, _params) = Group::create_apq_group(
                    &mut *txn,
                    leaf_signer,
                    user_id.clone(),
                    IdentityLinkWrapperKey::random()?,
                    t_group_id.clone(),
                    pq_group_id,
                    NewGroupContext::SelfGroup(GroupData::empty()),
                    None,
                    None,
                )?;
                group.store(&mut *txn).await?;

                UserProfileKey::random(&user_id)?
                    .store_own(&mut *txn)
                    .await?;

                Ok(())
            })
            .await?;

        Ok((pool, user_signing_key, t_group_id))
    }

    /// An APQ key package for a second device joining the self group, shaped
    /// like the one a freshly linked device generates.
    async fn linked_device_key_package(
        txn: &mut WriteDbTransaction<'_>,
        user_signing_key: &UserSigningKey,
        client_id: Uuid,
    ) -> anyhow::Result<ApqKeyPackage> {
        let signer = SelfGroupSigningKey::generate(client_id, user_signing_key)?;
        let credential = signer.credential().to_credential()?;
        self_group_key_package(txn, &signer, credential).await
    }

    /// An APQ key package for a self-group leaf with the key `signer` and the T credential
    /// `t_credential`, shaped like the one a freshly linked device generates.
    pub(crate) async fn self_group_key_package(
        txn: &mut WriteDbTransaction<'_>,
        signer: &SelfGroupSigningKey,
        t_credential: openmls::prelude::Credential,
    ) -> anyhow::Result<ApqKeyPackage> {
        use aircommon::{
            crypto::hpke::{ClientIdDecryptionKey, HpkeEncryptable},
            identifiers::{ClientConfig, QsReference},
            mls_group_config::{APQ_CIPHERSUITE, self_group_leaf_node_capabilities},
        };
        use apqmls::authentication::ApqCredentialWithKey;
        use openmls::prelude::{Credential, CredentialType, CredentialWithKey, SignaturePublicKey};

        use crate::groups::{client_reference_extension, openmls_provider::AirOpenMlsProvider};

        let signature_key = SignaturePublicKey::from(signer.verifying_key().clone());
        let credential = ApqCredentialWithKey {
            t_credential: CredentialWithKey {
                credential: t_credential,
                signature_key: signature_key.clone(),
            },
            pq_credential: CredentialWithKey {
                credential: Credential::new(CredentialType::Basic, Vec::new()),
                signature_key,
            },
        };

        let client_reference = QsReference {
            client_homeserver_domain: "example.com".parse()?,
            sealed_reference: ClientConfig {
                client_id: QsClientId::random(&mut rand::rng()),
                push_token_ear_key: None,
            }
            .encrypt(
                ClientIdDecryptionKey::generate()?.encryption_key(),
                &[],
                &[],
            )?,
        };
        let mut leaf_node_extensions = ClientAppData::current().leaf_node_extensions();
        leaf_node_extensions.add(client_reference_extension(&client_reference)?)?;

        let key_package_extensions = ClientAppData::current().key_package_extensions();

        let provider = AirOpenMlsProvider::new(txn.as_mut());
        let bundle = ApqKeyPackage::builder()
            .key_package_extensions(key_package_extensions)
            .leaf_node_capabilities(self_group_leaf_node_capabilities())
            .leaf_node_extensions(leaf_node_extensions)
            .build(&provider, APQ_CIPHERSUITE, signer, credential)?;
        Ok(bundle.into_key_package())
    }

    fn linked_device(client_id: Uuid) -> LinkedDevice {
        LinkedDevice {
            client_id,
            name: "Work laptop".to_owned(),
            ..Default::default()
        }
    }

    /// The linking add stages its commit and persists the job in the same
    /// transaction, so a send that never happens leaves a job to retry rather
    /// than an orphaned staged commit.
    #[tokio::test(flavor = "multi_thread")]
    async fn create_add_client_stores_job_with_staged_commit() -> anyhow::Result<()> {
        let (pool, signing_key, group_id) = setup_self_group().await?;
        let wai_key = WelcomeAttributionInfoEarKey::random()?;
        let client_id = Uuid::new_v4();

        pool.write()
            .await?
            .with_transaction(async |txn| -> anyhow::Result<()> {
                let key_package = linked_device_key_package(txn, &signing_key, client_id).await?;
                PendingChatOperation::create_add_client(
                    txn,
                    &signing_key,
                    &wai_key,
                    key_package,
                    linked_device(client_id),
                )
                .await?;
                Ok(())
            })
            .await?;

        // The job is persisted and decodes back into an add.
        let job = PendingChatOperation::load_by_group_id(pool.read().await?, &group_id)
            .await?
            .expect("add job should be stored");
        assert!(matches!(job.operation, OperationType::SelfGroupAdd { .. }));
        assert_eq!(job.operation.to_string(), "self_group_add");

        // The staged commit is durable, so the self group no longer loads clean.
        assert!(
            Group::load_clean_verified(pool.read().await?, &group_id)
                .await
                .is_err(),
            "the staged add commit should block a clean load"
        );

        Ok(())
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_failed_add_marks_its_device_link_failed() -> anyhow::Result<()> {
        use aircommon::crypto::signatures::keys::QsClientSigningKey;

        use crate::clients::multi_device::device_link::{
            DeviceLinkState, ProvisionedQueue, SelfGroupJoinRequest,
        };

        let (pool, signing_key, _group_id) = setup_self_group().await?;
        let wai_key = WelcomeAttributionInfoEarKey::random()?;
        let client_id = Uuid::new_v4();
        let queue = ProvisionedQueue {
            qs_client_id: Uuid::new_v4().into(),
            qs_client_signing_key: QsClientSigningKey::generate()?,
        };
        let deadline = Utc::now() + Duration::minutes(10);

        let link_id = pool
            .write()
            .await?
            .with_transaction(async |txn| -> anyhow::Result<Uuid> {
                let link_id = DeviceLink::create(&mut *txn, queue, deadline).await?;
                let key_package = linked_device_key_package(txn, &signing_key, client_id).await?;
                let request = SelfGroupJoinRequest {
                    key_package: key_package.clone(),
                    device: linked_device(client_id),
                };
                DeviceLink::request_add(&mut *txn, link_id, request, deadline).await?;
                let job = PendingChatOperation::create_add_client(
                    txn,
                    &signing_key,
                    &wai_key,
                    key_package,
                    linked_device(client_id),
                )
                .await?;
                let failure = DeviceLinkFailure::DeviceLimitReached { max_devices: 2 };
                job.roll_back_self_group_intent(txn, failure).await?;
                Ok(link_id)
            })
            .await?;

        let link = DeviceLink::load(pool.read().await?, link_id)
            .await?
            .expect("the link should be stored");
        assert_eq!(link.state, DeviceLinkState::Failed);
        assert_eq!(
            link.failure,
            Some(DeviceLinkFailure::DeviceLimitReached { max_devices: 2 })
        );
        Ok(())
    }

    /// Discarding the add job (what a foreign commit and the terminal-failure
    /// path both do) drops the staged commit, so the self group is usable
    /// again instead of being wedged by a failed linking attempt.
    #[tokio::test(flavor = "multi_thread")]
    async fn discard_add_client_op_unwedges_self_group() -> anyhow::Result<()> {
        let (pool, signing_key, group_id) = setup_self_group().await?;
        let wai_key = WelcomeAttributionInfoEarKey::random()?;
        let client_id = Uuid::new_v4();

        pool.write()
            .await?
            .with_transaction(async |txn| -> anyhow::Result<()> {
                let key_package = linked_device_key_package(txn, &signing_key, client_id).await?;
                let mut job = PendingChatOperation::create_add_client(
                    txn,
                    &signing_key,
                    &wai_key,
                    key_package,
                    linked_device(client_id),
                )
                .await?;

                job.group
                    .group_mut()
                    .discard_pending_commit(&mut *txn)
                    .await?;
                PendingChatOperation::discard(txn, job.group_id(), &job.operation).await?;
                Ok(())
            })
            .await?;

        assert!(
            PendingChatOperation::load_by_group_id(pool.read().await?, &group_id)
                .await?
                .is_none(),
            "the add job should be gone"
        );
        assert!(
            Group::load_clean_verified(pool.read().await?, &group_id)
                .await?
                .is_some(),
            "the self group should load clean again"
        );

        Ok(())
    }

    pub(crate) async fn setup_group_and_chat()
    -> anyhow::Result<(DbAccess, VerifiedGroup, ChatId, UserSigningKey)> {
        let pool = DbAccess::for_tests(open_db_in_memory().await?);
        let mut connection = pool.write().await?;

        let user_id = UserId::random("example.com".parse().unwrap());
        let (_aic_sk, signing_key) = create_test_credentials(user_id.clone());

        let qgid = QualifiedGroupId::new(Uuid::new_v4(), user_id.domain().clone());
        let group_id = GroupId::from(qgid);

        let identity_link_wrapper_key = IdentityLinkWrapperKey::random()?;

        let (group, _) = Group::create_group(
            &mut connection,
            &signing_key,
            identity_link_wrapper_key,
            group_id.clone(),
            NewGroupContext::LegacyChat(GroupData::empty()),
            None,
        )?;
        group.store(&mut connection).await?;
        let group = VerifiedGroup::new_for_test(group);

        // Loading a group resolves the owner's identity, which requires an own_client_info row.
        OwnClientInfo {
            qs_user_id: QsUserId::random(),
            qs_client_id: QsClientId::random(&mut rand::rng()),
            user_id: user_id.clone(),
            client_id: Uuid::new_v4(),
            self_group_id: None,
            self_group_signing_key: None,
        }
        .store(&mut connection)
        .await?;

        let chat = Chat::new_group_chat(
            group_id.clone(),
            ChatAttributes::new("Test chat".into(), None),
        );
        let chat_id = chat.id();
        chat.store(&mut connection).await?;

        Ok((pool, group, chat_id, signing_key))
    }

    /// A group and its chat with a pending leave operation.
    pub(crate) async fn setup_group_with_pending_operation() -> anyhow::Result<(DbAccess, ChatId)> {
        let (pool, mut group, chat_id, signing_key) = setup_group_and_chat().await?;
        let leave_params = group
            .group_mut()
            .stage_leave_group(pool.write().await?, &signing_key)?;
        PendingChatOperation::new(group, OperationType::Leave(Box::new(leave_params)))
            .store(pool.write().await?)
            .await?;
        Ok((pool, chat_id))
    }

    /// A group and its chat with a pending delete operation.
    pub(crate) async fn setup_group_with_pending_delete() -> anyhow::Result<(DbAccess, GroupId)> {
        let (pool, mut group, _chat_id, signing_key) = setup_group_and_chat().await?;
        let group_id = group.group_id().clone();
        let params = group
            .group_mut()
            .stage_delete(
                pool.write().await?,
                &signing_key,
                Some(GroupTombstone::deleted(TimeStamp::now())),
            )
            .await?;
        PendingChatOperation::new(group, OperationType::Delete(Box::new(params)))
            .store(pool.write().await?)
            .await?;
        Ok((pool, group_id))
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn store_and_load_roundtrip() -> anyhow::Result<()> {
        let (pool, mut group, chat_id, signing_key) = setup_group_and_chat().await?;

        let leave_params = group
            .group_mut()
            .stage_leave_group(pool.write().await?, &signing_key)?;
        let pending =
            PendingChatOperation::new(group, OperationType::Leave(Box::new(leave_params)));

        pending.store(pool.write().await?).await?;

        let loaded = PendingChatOperation::load(pool.read().await?, &chat_id)
            .await?
            .expect("Loading stored operation failed");

        assert!(matches!(loaded.operation, OperationType::Leave(_)));
        assert_eq!(loaded.group.group_id(), pending.group.group_id());
        assert_eq!(loaded.retry_due_at, pending.retry_due_at);

        Ok(())
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn update_retry_due_at_persists() -> anyhow::Result<()> {
        let (pool, mut group, chat_id, signing_key) = setup_group_and_chat().await?;
        let mut connection = pool.write().await?;

        let leave_params = group
            .group_mut()
            .stage_leave_group(&mut connection, &signing_key)?;
        let mut pending =
            PendingChatOperation::new(group, OperationType::Leave(Box::new(leave_params)));
        pending.store(&mut connection).await?;

        let new_timestamp = Utc::now() + Duration::seconds(30);
        pending
            .update_retry_due_at(&mut connection, new_timestamp)
            .await?;

        let reloaded = PendingChatOperation::load(&mut connection, &chat_id)
            .await?
            .expect("should load");
        assert_eq!(reloaded.retry_due_at, Some(new_timestamp));

        Ok(())
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn mark_as_waiting_for_queue_response_updates_status() -> anyhow::Result<()> {
        let (pool, mut group, _chat_id, signing_key) = setup_group_and_chat().await?;
        let mut connection = pool.write().await?;

        let leave_params = group
            .group_mut()
            .stage_leave_group(&mut connection, &signing_key)?;
        let pending =
            PendingChatOperation::new(group, OperationType::Leave(Box::new(leave_params)));
        pending.store(&mut connection).await?;

        // Initially the job is ready to retry.
        let uuid = Uuid::new_v4();
        let now = Utc::now();
        connection
            .with_transaction(async |txn| {
                let ready = PendingChatOperation::dequeue(&mut *txn, uuid, now).await?;
                assert!(ready.is_some());

                pending
                    .mark_as_waiting_for_queue_response(&mut *txn)
                    .await?;

                // After marking, it should no longer be returned for retries.
                let uuid = Uuid::new_v4();
                let ready = PendingChatOperation::dequeue(txn, uuid, now).await?;
                assert!(ready.is_none());

                Ok(())
            })
            .await
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn delete_removes_pending_operation() -> anyhow::Result<()> {
        let (pool, mut group, chat_id, signing_key) = setup_group_and_chat().await?;
        let mut connection = pool.write().await?;

        let leave_params = group
            .group_mut()
            .stage_leave_group(&mut connection, &signing_key)?;
        let pending =
            PendingChatOperation::new(group, OperationType::Leave(Box::new(leave_params)));
        pending.store(&mut connection).await?;

        // Delete and ensure the row is gone.
        connection
            .with_transaction(async |txn| {
                PendingChatOperation::delete(&mut *txn, pending.group.group_id()).await?;

                let loaded = PendingChatOperation::load(&mut *txn, &chat_id).await?;
                assert!(loaded.is_none());

                let uuid = Uuid::new_v4();
                let now = Utc::now();
                let ready = PendingChatOperation::dequeue(txn, uuid, now).await?;
                assert!(ready.is_none());

                Ok(())
            })
            .await
    }

    fn deleted_at() -> TimeStamp {
        Utc.with_ymd_and_hms(2026, 10, 13, 12, 0, 0).unwrap().into()
    }

    fn tombstone_in(extensions: &Extensions<GroupContext>) -> Option<GroupTombstone> {
        GroupAppData::tombstone(extensions)
    }

    async fn setup_apq_group() -> anyhow::Result<(DbAccess, VerifiedGroup, UserSigningKey)> {
        let (pool, _group, _chat_id, signing_key) = setup_group_and_chat().await?;
        let mut connection = pool.write().await?;
        let user_id = signing_key.credential().user_id().clone();
        let domain = user_id.domain().clone();
        let (group, _params) = Group::create_apq_group(
            &mut connection,
            LeafSigningKeyRef::User(&signing_key),
            user_id,
            IdentityLinkWrapperKey::random()?,
            GroupId::from(QualifiedGroupId::new(Uuid::new_v4(), domain.clone())),
            GroupId::from(QualifiedGroupId::new(Uuid::new_v4(), domain)),
            NewGroupContext::Chat(GroupData::empty()),
            None,
            None,
        )?;
        group.store(&mut connection).await?;
        Ok((pool, VerifiedGroup::new_for_test(group), signing_key))
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn delete_records_the_tombstone_in_the_group_context() -> anyhow::Result<()> {
        let (pool, mut group, _chat_id, signing_key) = setup_group_and_chat().await?;
        let mut connection = pool.write().await?;
        assert_eq!(tombstone_in(group.group().mls_group().extensions()), None);

        Box::pin(
            connection.with_transaction(async |txn| -> anyhow::Result<()> {
                group
                    .group_mut()
                    .stage_delete(
                        &mut *txn,
                        &signing_key,
                        Some(GroupTombstone::deleted(deleted_at())),
                    )
                    .await?;
                Ok(())
            }),
        )
        .await?;

        let staged = group
            .group()
            .mls_group()
            .pending_commit()
            .expect("delete commit staged");
        assert_eq!(
            tombstone_in(staged.group_context().extensions()),
            Some(GroupTombstone::deleted(deleted_at()))
        );
        Ok(())
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn delete_without_tombstone_leaves_the_group_context_alone() -> anyhow::Result<()> {
        let (pool, mut group, _chat_id, signing_key) = setup_group_and_chat().await?;
        let mut connection = pool.write().await?;

        Box::pin(
            connection.with_transaction(async |txn| -> anyhow::Result<()> {
                group
                    .group_mut()
                    .stage_delete(&mut *txn, &signing_key, None)
                    .await?;
                Ok(())
            }),
        )
        .await?;

        let staged = group
            .group()
            .mls_group()
            .pending_commit()
            .expect("delete commit staged");
        assert_eq!(tombstone_in(staged.group_context().extensions()), None);
        Ok(())
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn apq_delete_records_the_tombstone_in_the_t_group_context_only() -> anyhow::Result<()> {
        let (pool, mut group, signing_key) = setup_apq_group().await?;
        let mut connection = pool.write().await?;

        Box::pin(
            connection.with_transaction(async |txn| -> anyhow::Result<()> {
                group
                    .group_mut()
                    .stage_apq_delete(
                        &mut *txn,
                        &signing_key,
                        Some(GroupTombstone::deleted(deleted_at())),
                    )
                    .await?;
                Ok(())
            }),
        )
        .await?;

        let t_staged = group
            .group()
            .mls_group()
            .pending_commit()
            .expect("T delete commit staged");
        assert_eq!(
            tombstone_in(t_staged.group_context().extensions()),
            Some(GroupTombstone::deleted(deleted_at()))
        );
        let pq_staged = group
            .group()
            .pq()
            .expect("PQ leg")
            .mls_group
            .pending_commit()
            .expect("PQ delete commit staged");
        assert_eq!(tombstone_in(pq_staged.group_context().extensions()), None);
        Ok(())
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn merging_the_delete_commit_yields_one_delete_group_message() -> anyhow::Result<()> {
        let (pool, mut group, chat_id, signing_key) = setup_group_and_chat().await?;
        let own_user_id = signing_key.credential().user_id().clone();
        let mut connection = pool.write().await?;

        let messages = Box::pin(
            connection.with_transaction(async |txn| -> anyhow::Result<_> {
                group
                    .group_mut()
                    .stage_delete(
                        &mut *txn,
                        &signing_key,
                        Some(GroupTombstone::deleted(deleted_at())),
                    )
                    .await?;
                let (messages, _group_data) = group
                    .merge_pending_commit(&mut *txn, None, TimeStamp::now())
                    .await?;
                CoreUser::store_new_messages(&mut *txn, chat_id, messages).await
            }),
        )
        .await?;

        let [message] = messages.as_slice() else {
            panic!("expected exactly one message, got {}", messages.len());
        };
        assert_eq!(
            message.message(),
            &Message::Event(EventMessage::System(SystemMessage::DeleteGroup(
                own_user_id
            )))
        );
        assert_eq!(
            tombstone_in(group.group().mls_group().extensions()),
            Some(GroupTombstone::deleted(deleted_at()))
        );
        Ok(())
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn abandon_delete_drops_the_parked_delete() -> anyhow::Result<()> {
        let (pool, mut group, _chat_id, signing_key) = setup_group_and_chat().await?;
        let group_id = group.group_id().clone();
        let mut connection = pool.write().await?;

        Box::pin(
            connection.with_transaction(async |txn| -> anyhow::Result<()> {
                let params = group
                    .group_mut()
                    .stage_delete(
                        &mut *txn,
                        &signing_key,
                        Some(GroupTombstone::deleted(TimeStamp::now())),
                    )
                    .await?;
                PendingChatOperation::new(group, OperationType::Delete(Box::new(params)))
                    .store(&mut *txn)
                    .await?;

                PendingChatOperation::abandon_delete(txn, &group_id).await?;

                assert!(
                    PendingChatOperation::load_by_group_id(&mut *txn, &group_id)
                        .await?
                        .is_none()
                );
                let group = Group::load(&mut *txn, &group_id).await?.unwrap();
                assert!(group.mls_group().pending_commit().is_none());
                Ok(())
            }),
        )
        .await
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn abandon_delete_keeps_another_parked_operation() -> anyhow::Result<()> {
        let (pool, mut group, _chat_id, signing_key) = setup_group_and_chat().await?;
        let group_id = group.group_id().clone();
        let mut connection = pool.write().await?;

        Box::pin(
            connection.with_transaction(async |txn| -> anyhow::Result<()> {
                let leave_params = group
                    .group_mut()
                    .stage_leave_group(&mut *txn, &signing_key)?;
                PendingChatOperation::new(group, OperationType::Leave(Box::new(leave_params)))
                    .store(&mut *txn)
                    .await?;

                PendingChatOperation::abandon_delete(txn, &group_id).await?;

                assert!(
                    PendingChatOperation::load_by_group_id(&mut *txn, &group_id)
                        .await?
                        .is_some()
                );
                Ok(())
            }),
        )
        .await
    }
}
