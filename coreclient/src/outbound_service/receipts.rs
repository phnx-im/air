// SPDX-FileCopyrightText: 2025 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

use std::collections::HashSet;

use aircommon::{
    credentials::keys::LeafSigningKey,
    crypto::aead::keys::GroupStateEarKey,
    identifiers::MimiId,
    messages::client_ds_out::{SendMessageCollisionTag, SendMessageParamsOut},
    time::TimeStamp,
};
use anyhow::Context;
use mimi_content::{
    Disposition, MessageStatus, MessageStatusReport, MimiContent, NestedPart, PerMessageStatus,
};
use openmls::group::GroupEpoch;
use tokio_util::sync::CancellationToken;
use tracing::{debug, error};
use uuid::Uuid;

use crate::{
    Chat, ChatId, ChatStatus, ChatType, MessageId,
    chats::StatusRecord,
    clients::{
        own_client_info::OwnClientInfo,
        user_settings::{ReadReceiptsSetting, UserSettingRecord},
    },
    db::access::WriteDbTransaction,
    groups::{
        Group, handle_group_gone_on_ds, openmls_provider::AirOpenMlsProvider, self_group::SelfGroup,
    },
    job::pending_chat_operation::PendingChatOperation,
    outbound_service::{
        error::OutboundServiceError, receipt_queue::DequeuedReceipts, resync::Resync,
        retry::RetryPolicy,
    },
};

use super::{OutboundService, OutboundServiceContext, SendOutcome, receipt_queue::ReceiptQueue};

impl OutboundService {
    /// Enqueues read receipts for messages the user just read in `chat_id`.
    ///
    /// The receipts are also the read marker the user's other devices follow.
    /// They go to the chat if `read_receipts_enabled`, and once sent there, a
    /// copy goes to the self group to wake up the other devices. Otherwise they
    /// only go to the self group, if other devices are linked.
    pub async fn enqueue_read_receipts(
        &self,
        chat_id: ChatId,
        read_messages: &[(MessageId, MimiId)],
        read_receipts_enabled: bool,
    ) -> anyhow::Result<()> {
        if read_messages.is_empty() {
            return Ok(());
        }
        let enqueued = self
            .context
            .db
            .with_write_transaction(async |txn| {
                enqueue_read_receipts_to(txn, chat_id, read_messages, read_receipts_enabled).await
            })
            .await?;
        if enqueued {
            self.notify_work();
        }
        Ok(())
    }

    pub(crate) async fn schedule_receipts<'a>(
        &self,
        txn: &mut WriteDbTransaction<'_>,
        chat_id: ChatId,
        statuses: impl Iterator<Item = (MessageId, &'a MimiId, MessageStatus)> + Send,
    ) -> anyhow::Result<()> {
        enqueue_unless_blocked(txn, chat_id, statuses).await?;
        self.notify_work();
        Ok(())
    }

    /// Schedules read receipts for messages the user just read, see
    /// [`enqueue_read_receipts`].
    pub(crate) async fn schedule_read_receipts(
        &self,
        txn: &mut WriteDbTransaction<'_>,
        chat_id: ChatId,
        read_messages: &[(MessageId, MimiId)],
    ) -> anyhow::Result<()> {
        if enqueue_read_receipts(txn, chat_id, read_messages).await? {
            self.notify_work();
        }
        Ok(())
    }
}

/// Enqueues read receipts for messages the user just read in `chat_id`.
///
/// Follows the stored read receipts setting. Returns `true` if it enqueued any
/// receipt.
pub(super) async fn enqueue_read_receipts(
    txn: &mut WriteDbTransaction<'_>,
    chat_id: ChatId,
    read_messages: &[(MessageId, MimiId)],
) -> anyhow::Result<bool> {
    if read_messages.is_empty() {
        return Ok(false);
    }
    let read_receipts_enabled = {
        let setting = UserSettingRecord::load_decoded::<ReadReceiptsSetting>(&mut *txn).await?;
        setting.is_none_or(|ReadReceiptsSetting(enabled)| enabled)
    };
    enqueue_read_receipts_to(txn, chat_id, read_messages, read_receipts_enabled).await
}

/// Enqueues read receipts for the chat, or for the self group if read receipts
/// are disabled.
///
/// [`OutboundService::enqueue_read_receipts`] describes the targets. Returns
/// `true` if it enqueued any receipt.
async fn enqueue_read_receipts_to(
    txn: &mut WriteDbTransaction<'_>,
    chat_id: ChatId,
    read_messages: &[(MessageId, MimiId)],
    read_receipts_enabled: bool,
) -> anyhow::Result<bool> {
    let target = if read_receipts_enabled {
        receipts_target(&mut *txn, chat_id).await?
    } else if SelfGroup::load_and_check_if_has_linked_device(&mut *txn).await? {
        SelfGroup::load_chat(&mut *txn).await?.map(|chat| chat.id())
    } else {
        None
    };
    let Some(target) = target else {
        return Ok(false);
    };
    let statuses = read_messages
        .iter()
        .map(|(message_id, mimi_id)| (*message_id, mimi_id, MessageStatus::Read));
    enqueue_unless_blocked(txn, target, statuses).await
}

async fn receipts_target(
    txn: &mut WriteDbTransaction<'_>,
    chat_id: ChatId,
) -> anyhow::Result<Option<ChatId>> {
    let chat = Chat::load(&mut *txn, &chat_id).await?;
    match chat.as_ref().map(Chat::chat_type) {
        Some(ChatType::PendingConnection(_)) => {
            Ok(SelfGroup::load_chat(&mut *txn).await?.map(|chat| chat.id()))
        }
        _ => Ok(Some(chat_id)),
    }
}

/// Enqueues a message if the chat is not blocked. Returns false if the chat is
/// blocked.
async fn enqueue_unless_blocked<'a>(
    txn: &mut WriteDbTransaction<'_>,
    chat_id: ChatId,
    statuses: impl Iterator<Item = (MessageId, &'a MimiId, MessageStatus)> + Send,
) -> anyhow::Result<bool> {
    if Chat::is_blocked(&mut *txn, chat_id).await? {
        return Ok(false);
    }

    for (message_id, mimi_id, status) in statuses {
        let receipt_queue = ReceiptQueue::new(message_id, status);
        receipt_queue.enqueue(&mut *txn, chat_id, mimi_id).await?;
    }

    Ok(true)
}

impl OutboundServiceContext {
    pub(super) async fn send_queued_receipts(
        &self,
        run_token: &CancellationToken,
    ) -> Result<(), OutboundServiceError> {
        loop {
            if run_token.is_cancelled() {
                return Ok(()); // the task is being stopped
            }

            // Identifies the receipts locked for one chat. Receipts are locked for
            // a while rather than per run, so a run-wide id would also cover the
            // receipts of chats kept earlier in the run.
            let task_id = Uuid::new_v4();

            let Some(DequeuedReceipts {
                chat_id,
                statuses,
                attempts,
            }) = ReceiptQueue::dequeue(self.db.write().await?, task_id, TimeStamp::now())
                .await
                .map_err(OutboundServiceError::fatal)?
            else {
                return Ok(());
            };

            if self.receipts_paused(chat_id).await? {
                continue;
            }

            debug!(?chat_id, num_statuses = statuses.len(), "dequeued receipt");

            let policy = RetryPolicy::REACTIONS_AND_RECEIPTS;
            match UnsentReceipt::new(statuses.iter().map(|(mimi_id, status)| (mimi_id, *status))) {
                Ok(Some(receipt)) => match policy.fatal_when_exhausted(
                    self.send_chat_receipt(chat_id, receipt, task_id).await,
                    attempts,
                ) {
                    Ok(ReceiptSendOutcome::Sent) => {
                        ReceiptQueue::remove(self.db.write().await?, task_id).await?;
                    }
                    Ok(ReceiptSendOutcome::Collided { delivered }) => {
                        // A sibling already delivered `delivered`; drop just those
                        // receipts from the queue. The rest stay locked so they are
                        // re-encrypted and resent at a later generation.
                        ReceiptQueue::remove_delivered(self.db.write().await?, task_id, &delivered)
                            .await?;
                        continue;
                    }
                    Err(OutboundServiceError::Fatal(error)) => {
                        error!(%error, ?chat_id, "Failed to send receipt; dropping");
                        ReceiptQueue::remove(self.db.write().await?, task_id).await?;
                        continue;
                    }
                    Err(OutboundServiceError::Recoverable(error)) => {
                        error!(%error, "Failed to send receipt; will retry later");
                        // Don't unlock the receipts now; they will be unlocked after a threshold.
                        if let Some((attempts, retry_at)) = policy.defer(error.cause, attempts) {
                            ReceiptQueue::record_failed_attempt(
                                self.db.write().await?,
                                task_id,
                                attempts,
                                retry_at.into(),
                            )
                            .await?;
                        }
                        continue;
                    }
                    Err(error) => return Err(error),
                },
                Ok(None) => {
                    // Nothing to send => Remove from the queue
                    ReceiptQueue::remove(self.db.write().await?, task_id).await?;
                }
                Err(error) => {
                    error!(%error, "Failed to create receipt; dropping");
                    // There is no chance we will be able to create a receipt next time
                    // => Remove from the queue
                    ReceiptQueue::remove(self.db.write().await?, task_id).await?;
                }
            };
        }
    }

    async fn send_chat_receipt(
        &self,
        chat_id: ChatId,
        unsent_receipt: UnsentReceipt,
        task_id: Uuid,
    ) -> Result<ReceiptSendOutcome, OutboundServiceError> {
        debug!(%chat_id, ?unsent_receipt, "sending receipt");

        // load chat
        let chat = self
            .db
            .with_read_transaction(async |txn| Chat::load(txn, &chat_id).await)
            .await?
            .with_context(|| format!("Can't find chat with id {chat_id}"))
            .map_err(OutboundServiceError::fatal)?;
        if let ChatStatus::Blocked = chat.status() {
            return Ok(ReceiptSendOutcome::Sent);
        }

        // Receipts queued for the self group reach only our other devices. They
        // wake them up if they include a read in a chat that is not muted.
        if OwnClientInfo::is_own_self_group(self.db.read().await?, chat.group_id()).await? {
            let wake_recipients = ReceiptQueue::locks_read_in_unmuted_chat(
                self.db.read().await?,
                task_id,
                TimeStamp::now(),
            )
            .await?;
            return self
                .send_receipt(&chat, unsent_receipt, wake_recipients)
                .await;
        }

        let report = unsent_receipt.report.clone();
        let outcome = self.send_receipt(&chat, unsent_receipt, false).await?;
        if let ReceiptSendOutcome::Sent = outcome
            && let Err(error) = self.copy_reads_to_self_group(&chat, report).await
        {
            error!(%error, %chat_id, "Failed to copy read receipts to the self group");
        }
        Ok(outcome)
    }

    /// Returns `true` if the receipts for `chat_id` have to wait for a resync or
    /// a pending chat operation.
    async fn receipts_paused(&self, chat_id: ChatId) -> Result<bool, OutboundServiceError> {
        if let Some(status) = Resync::status_for_chat(self.db.read().await?, &chat_id).await? {
            debug!(?chat_id, ?status, "Skipping sending receipt due to resync");
            return Ok(true);
        }
        if PendingChatOperation::is_pending_for_chat(self.db.read().await?, chat_id).await? {
            debug!(
                ?chat_id,
                "Skipping sending receipt due to pending chat operation"
            );
            return Ok(true);
        }
        Ok(false)
    }

    /// Sends the read receipts of `report` to the self group, with a push for
    /// our other devices.
    async fn copy_reads_to_self_group(
        &self,
        chat: &Chat,
        report: MessageStatusReport,
    ) -> Result<(), OutboundServiceError> {
        if chat.is_muted() {
            return Ok(());
        }
        let statuses = report
            .statuses
            .into_iter()
            .filter(|status| status.status == MessageStatus::Read)
            .collect();
        let Some(receipt) = UnsentReceipt::from_report(MessageStatusReport { statuses })
            .map_err(OutboundServiceError::fatal)?
        else {
            return Ok(());
        };
        let self_chat = self
            .db
            .with_read_transaction(async |txn| {
                if !SelfGroup::load_and_check_if_has_linked_device(&mut *txn).await? {
                    return Ok(None);
                }
                SelfGroup::load_chat(txn).await
            })
            .await?;
        let Some(self_chat) = self_chat else {
            return Ok(());
        };
        if self.receipts_paused(self_chat.id()).await? {
            return Ok(());
        }
        // A collision means a sibling already sent the same copy.
        self.send_receipt(&self_chat, receipt, true).await?;
        Ok(())
    }

    /// Sends `unsent_receipt` to the group of `chat` and stores its report.
    ///
    /// The DS sends the recipients a push only if `wake_recipients`.
    async fn send_receipt(
        &self,
        chat: &Chat,
        unsent_receipt: UnsentReceipt,
        wake_recipients: bool,
    ) -> Result<ReceiptSendOutcome, OutboundServiceError> {
        let chat_id = chat.id();

        // load group and create MLS message
        let (group_state_ear_key, mut params, signer) = self
            .new_mls_message(
                chat,
                unsent_receipt.content,
                Some(unsent_receipt.report.clone()),
            )
            .await
            .map_err(OutboundServiceError::fatal)?;
        if wake_recipients {
            params.suppress_notifications = false;
        }
        let signer = signer.as_ref();
        let epoch = params.epoch;
        let sent_tags = params.collision_tags.clone();
        let generation = params.generation;

        // send MLS message to DS
        if let Err(ds_error) = self
            .api_clients
            .get(&chat.owner_domain())
            .map_err(OutboundServiceError::fatal)?
            .ds_send_message(params, &signer, &group_state_ear_key)
            .await
        {
            if ds_error.is_not_found() {
                self.db
                    .with_write_transaction(async |txn| {
                        handle_group_gone_on_ds(txn, chat.group_id(), &ds_error).await
                    })
                    .await
                    .map_err(OutboundServiceError::fatal)?;
                return Err(ds_error.into());
            }

            let collisions = ds_error.process_tag_collisions(&sent_tags);
            if collisions.is_empty() {
                return Err(ds_error.into());
            }

            // The DS rejects the whole message on any collision.
            // Split the report into the receipts a sibling already
            // delivered (their tag collided) and the ones still pending.
            let (delivered, any_pending) =
                partition_collided_receipts(&unsent_receipt.report, &sent_tags, &collisions);

            // Record the receipts a sibling already delivered so we treat them as
            // sent and stop trying to resend them.
            if !delivered.statuses.is_empty() {
                self.store_receipt_report(delivered.clone()).await?;
            }

            if any_pending {
                // Either the generation collided, or only some receipts did. The
                // surviving receipts must be re-encrypted and resent at a later
                // generation, so leave them queued.
                debug!(%chat_id, "Receipt collided; re-enqueuing surviving receipts for a later generation");
                return Ok(ReceiptSendOutcome::Collided { delivered });
            } else {
                // Every receipt was already delivered by a sibling (the
                // generation collision, if any, is moot — nothing left to send).
                debug!(%chat_id, "All receipts already delivered by a sibling; treating as sent");
                return Ok(ReceiptSendOutcome::Sent);
            }
        }

        // message accepted by DS, confirm.
        self.confirm_mls_message(chat, epoch, generation)
            .await
            .inspect_err(|error| error!(%error, "failed to confirm MLS message"))
            .ok();

        // store delivery receipt report
        self.store_receipt_report(unsent_receipt.report).await?;

        Ok(ReceiptSendOutcome::Sent)
    }

    /// Record `report` locally as sent by this user (a sibling may have been the
    /// one to actually deliver it).
    async fn store_receipt_report(
        &self,
        report: MessageStatusReport,
    ) -> Result<(), OutboundServiceError> {
        self.db
            .with_write_transaction(async |txn| {
                StatusRecord::borrowed(self.user_id(), report, TimeStamp::now())
                    .store_report(txn)
                    .await
            })
            .await
            .map_err(OutboundServiceError::fatal)
    }

    /// Creates a new MLS message for the given chat and returns the signer used.
    ///
    /// The MLS content is signed by our leaf, which for the self group uses a
    /// per-device key that differs from the shared user credential key. The DS
    /// request envelope is signed by the caller with the same per-group key.
    pub(super) async fn new_mls_message(
        &self,
        chat: &Chat,
        mimi_content: MimiContent,
        message_status_report: Option<MessageStatusReport>,
    ) -> anyhow::Result<(GroupStateEarKey, SendMessageParamsOut, LeafSigningKey)> {
        let signer = self.signer_for_group(chat.group_id()).await?;
        let (group_state_ear_key, params) = self
            .db
            .with_write_transaction(async |txn| -> anyhow::Result<_> {
                let group_id = chat.group_id();
                let mut group = Group::load_clean(&mut *txn, group_id)
                    .await?
                    .with_context(|| format!("Can't find group with id {group_id:?}"))?;
                let provider = AirOpenMlsProvider::new(txn.as_mut());
                let params = group.create_message(
                    &provider,
                    &signer.as_ref(),
                    mimi_content,
                    message_status_report,
                )?;
                Ok((group.group_state_ear_key().clone(), params))
            })
            .await?;
        Ok((group_state_ear_key, params, signer))
    }

    /// Confirms a MLS message was sent to the DS.
    pub(super) async fn confirm_mls_message(
        &self,
        chat: &Chat,
        epoch: GroupEpoch,
        generation: u32,
    ) -> anyhow::Result<()> {
        self.db
            .with_write_transaction(async |txn| {
                let group_id = chat.group_id();
                let mut group = Group::load(&mut *txn, group_id)
                    .await?
                    .with_context(|| format!("Can't find group with id {group_id:?}"))?;
                let provider = AirOpenMlsProvider::new(txn.as_mut());
                group.confirm_application_message(&provider, epoch, generation)?;
                Ok(())
            })
            .await
    }

    /// Sends an application message to the chat's group and confirms it once
    /// the DS accepted it.
    pub(super) async fn send_application_message(
        &self,
        chat: &Chat,
        content: MimiContent,
    ) -> Result<SendOutcome, OutboundServiceError> {
        let (group_state_ear_key, params, signer) = self
            .new_mls_message(chat, content, None)
            .await
            .map_err(OutboundServiceError::fatal)?;
        let signer = signer.as_ref();
        let epoch = params.epoch;
        let sent_tags = params.collision_tags.clone();
        let generation = params.generation;

        if let Err(ds_error) = self
            .api_clients
            .get(&chat.owner_domain())
            .map_err(OutboundServiceError::fatal)?
            .ds_send_message(params, &signer, &group_state_ear_key)
            .await
        {
            if ds_error.is_not_found() {
                self.db
                    .with_write_transaction(async |txn| {
                        handle_group_gone_on_ds(txn, chat.group_id(), &ds_error).await
                    })
                    .await
                    .map_err(OutboundServiceError::fatal)?;
                return Err(ds_error.into());
            }
            if !ds_error.process_tag_collisions(&sent_tags).is_empty() {
                return Ok(SendOutcome::Collided);
            }
            return Err(ds_error.into());
        }

        self.confirm_mls_message(chat, epoch, generation)
            .await
            .inspect_err(|error| error!(%error, "failed to confirm MLS message"))
            .ok();
        Ok(SendOutcome::Sent)
    }
}

enum ReceiptSendOutcome {
    /// The receipt was delivered, or every per-message status it carried had
    /// already been delivered by a sibling. All rows locked for this task can be
    /// removed from the queue.
    Sent,
    /// A collision occurred. `delivered` are the per-message statuses a sibling
    /// had already delivered — remove just those from the queue. The remaining
    /// locked rows are left in place so they are re-encrypted and resent at a
    /// later generation.
    Collided { delivered: MessageStatusReport },
}

/// Split `report` into the per-message statuses whose collision tag the DS
/// reported as already present (a sibling client already delivered them), and a
/// flag indicating whether any statuses still need (re)sending.
fn partition_collided_receipts(
    report: &MessageStatusReport,
    sent_tags: &[SendMessageCollisionTag],
    collisions: &[SendMessageCollisionTag],
) -> (MessageStatusReport, bool) {
    let collided: HashSet<i64> = collisions.iter().map(|tag| tag.value()).collect();
    let receipt_tags = sent_tags
        .iter()
        .filter(|tag| !matches!(tag, SendMessageCollisionTag::Generation(_)));

    let mut delivered = Vec::new();
    let mut any_pending = false;
    for (status, tag) in report.statuses.iter().zip(receipt_tags) {
        if collided.contains(&tag.value()) {
            delivered.push(status.clone());
        } else {
            any_pending = true;
        }
    }

    (
        MessageStatusReport {
            statuses: delivered,
        },
        any_pending,
    )
}

/// Not yet sent receipt message consisting of the content to send and a local message status
/// report.
#[derive(Debug)]
struct UnsentReceipt {
    report: MessageStatusReport,
    content: MimiContent,
}

impl UnsentReceipt {
    fn new<'a>(
        statuses: impl IntoIterator<Item = (&'a MimiId, MessageStatus)>,
    ) -> anyhow::Result<Option<Self>> {
        let report = MessageStatusReport {
            statuses: statuses
                .into_iter()
                .map(|(id, status)| PerMessageStatus {
                    mimi_id: (*id).into(),
                    status,
                })
                .collect(),
        };
        Self::from_report(report)
    }

    fn from_report(report: MessageStatusReport) -> anyhow::Result<Option<Self>> {
        if report.statuses.is_empty() {
            return Ok(None);
        }

        let content = MimiContent {
            salt: aircommon::crypto::secrets::Secret::<16>::random()?
                .secret()
                .to_vec(),
            nested_part: NestedPart::SinglePart {
                disposition: Disposition::Unspecified,
                content_type: "application/mimi-message-status".to_owned(),
                content: report.serialize()?,
                language: Default::default(),
            },
            ..Default::default()
        };

        Ok(Some(Self { report, content }))
    }
}

#[cfg(test)]
mod tests {
    use aircommon::messages::client_ds_out::SendMessageCollisionTag;
    use mimi_content::{MessageStatus, MessageStatusReport, PerMessageStatus};

    use super::partition_collided_receipts;

    fn status(mimi_id: u8, status: MessageStatus) -> PerMessageStatus {
        PerMessageStatus {
            mimi_id: mimi_content::MimiId([mimi_id; 32]),
            status,
        }
    }

    fn fixture() -> (MessageStatusReport, Vec<SendMessageCollisionTag>) {
        let report = MessageStatusReport {
            statuses: vec![
                status(10, MessageStatus::Delivered),
                status(11, MessageStatus::Read),
            ],
        };
        let sent_tags = vec![
            SendMessageCollisionTag::generation(0),
            SendMessageCollisionTag::delivery_receipt(1),
            SendMessageCollisionTag::read_receipt(2),
        ];
        (report, sent_tags)
    }

    #[test]
    fn partition_collided_receipts_generation_only_collision_keeps_all_receipts() {
        let (report, sent_tags) = fixture();
        let collisions = vec![SendMessageCollisionTag::generation(0)];

        let (delivered, any_pending) =
            partition_collided_receipts(&report, &sent_tags, &collisions);

        assert!(delivered.statuses.is_empty());
        assert!(any_pending);
    }

    #[test]
    fn partition_collided_receipts_single_receipt_collision_drops_only_that_receipt() {
        let (report, sent_tags) = fixture();
        let collisions = vec![SendMessageCollisionTag::delivery_receipt(1)];

        let (delivered, any_pending) =
            partition_collided_receipts(&report, &sent_tags, &collisions);

        assert_eq!(
            delivered.statuses,
            vec![status(10, MessageStatus::Delivered)]
        );
        assert!(any_pending);
    }

    #[test]
    fn partition_collided_receipts_all_receipts_collided_leaves_nothing_pending() {
        let (report, sent_tags) = fixture();
        let collisions = vec![
            SendMessageCollisionTag::delivery_receipt(1),
            SendMessageCollisionTag::read_receipt(2),
        ];

        let (delivered, any_pending) =
            partition_collided_receipts(&report, &sent_tags, &collisions);

        assert_eq!(delivered.statuses, report.statuses);
        assert!(!any_pending);
    }

    #[test]
    fn partition_collided_receipts_generation_and_receipt_collision_drops_only_that_receipt() {
        let (report, sent_tags) = fixture();
        let collisions = vec![
            SendMessageCollisionTag::generation(0),
            SendMessageCollisionTag::read_receipt(2),
        ];

        let (delivered, any_pending) =
            partition_collided_receipts(&report, &sent_tags, &collisions);

        assert_eq!(delivered.statuses, vec![status(11, MessageStatus::Read)]);
        assert!(any_pending);
    }

    #[test]
    fn partition_collided_receipts_all_receipts_and_generation_collided_leaves_nothing_pending() {
        let (report, sent_tags) = fixture();
        let collisions = vec![
            SendMessageCollisionTag::generation(0),
            SendMessageCollisionTag::delivery_receipt(1),
            SendMessageCollisionTag::read_receipt(2),
        ];

        let (delivered, any_pending) =
            partition_collided_receipts(&report, &sent_tags, &collisions);

        assert_eq!(delivered.statuses, report.statuses);
        assert!(!any_pending);
    }

    #[test]
    fn partition_collided_receipts_no_collision_keeps_all_receipts_pending() {
        let (report, sent_tags) = fixture();

        let (delivered, any_pending) = partition_collided_receipts(&report, &sent_tags, &[]);

        assert!(delivered.statuses.is_empty());
        assert!(any_pending);
    }

    #[test]
    fn partition_collided_receipts_generation_tag_value_is_never_treated_as_a_receipt() {
        // A generation tag whose value coincides with a colliding value should
        // not drop a receipt: only the non-generation tags are paired against
        // the report statuses.
        let report = MessageStatusReport {
            statuses: vec![status(10, MessageStatus::Delivered)],
        };
        let sent_tags = vec![
            SendMessageCollisionTag::generation(42),
            SendMessageCollisionTag::delivery_receipt(99),
        ];
        let collisions = vec![SendMessageCollisionTag::generation(42)];

        let (delivered, any_pending) =
            partition_collided_receipts(&report, &sent_tags, &collisions);

        assert!(delivered.statuses.is_empty());
        assert!(any_pending);
    }
}
