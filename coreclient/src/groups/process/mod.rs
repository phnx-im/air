// SPDX-FileCopyrightText: 2025 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

mod aad;
mod self_group_payload;
mod validation;

use aircommon::{
    credentials::{LeafCredential, UserCredential},
    crypto::{aead::keys::EncryptedUserProfileKey, indexed_aead::keys::UserProfileKey},
    utils::removed_client,
};
use airprotos::client::app_data::GroupAppData;
use anyhow::{Context, Result, bail, ensure};
use apqmls::{
    ApqMlsGroupMut,
    extension::ApqInfo,
    messages::ApqProtocolMessage,
    processing::{ApqProcessMessageError, ApqProcessedMessage, resolve_partial_commit},
};
use openmls::{
    components::vc_derivation_info::VirtualClientsError,
    framing::errors::{MessageDecryptionError, SecretTreeError},
    group::{GroupEpoch, ProcessMessageError, StageCommitError, ValidationError},
    prelude::{
        GroupId, LeafNodeIndex, MlsGroup, ProcessedMessage, ProcessedMessageContent, Proposal,
        ProtocolMessage, Sender, StagedCommit,
    },
};
use openmls_traits::OpenMlsProvider;
use tracing::{debug, error, instrument, warn};

use crate::{
    chats::connection_requests::ConnectionRequestEffects,
    clients::api_clients::ApiClients,
    db::access::WriteDbTransaction,
    groups::{
        Group, GroupLegs, InconsistentGroupLegs, NewMemberProposalRejected,
        openmls_provider::AirOpenMlsProvider,
        process::{
            self_group_payload::apply_self_group_payload,
            validation::{ensure_self_group_commit, verify_pq_update_path_signature_key},
        },
    },
    job::pending_chat_operation::PendingChatOperation,
    outbound_service::resync::{Resync, ResyncReason},
};

pub(crate) enum ProcessMessageResult {
    Processed(Box<ProcessMessageProcessed>),
    /// This message was skipped because we have processed it (or its side-effect) already.
    Ignored,
    /// We got a message that we can't process from our current group state, e.g. because it's too
    /// far in the future or because the local PQ group state is missing. Only a resync can recover
    /// the group.
    ResyncRequired(ResyncReason),
}

pub(crate) struct ProcessMessageProcessed {
    pub(crate) processed_message: ProcessedMessage,
    pub(crate) we_were_removed: bool,
    pub(crate) profile_infos: Vec<(UserCredential, UserProfileKey)>,
    /// What a sibling's self-group commit did to connection requests.
    pub(crate) connection_request_effects: ConnectionRequestEffects,
}

struct PostProcessState {
    sender_index: LeafNodeIndex,
    we_were_removed: bool,
    encrypted_profile_infos: Vec<(UserCredential, EncryptedUserProfileKey)>,
    connection_request_effects: ConnectionRequestEffects,
}

struct PostProcessAadResult {
    we_were_removed: bool,
    encrypted_profile_infos: Vec<(UserCredential, EncryptedUserProfileKey)>,
}

impl Group {
    /// Process inbound message
    ///
    /// Returns the processed message, whether the group was deleted, as well as
    /// the sender's user credential
    #[instrument(skip_all, fields(group_id = ?self.group_id()))]
    pub(crate) async fn process_message(
        &mut self,
        txn: &mut WriteDbTransaction<'_>,
        api_clients: &ApiClients,
        own_user_credential: &UserCredential,
        message: impl Into<ProtocolMessage>,
    ) -> Result<ProcessMessageResult> {
        let message: ProtocolMessage = message.into();
        let epoch_check = EpochCheck::new(
            message.is_handshake_message(),
            message.epoch(),
            self.mls_group.epoch(),
        );
        if let Some(result) = epoch_check.into_skipped_result() {
            return Ok(result);
        }

        let processed_message = {
            let provider = AirOpenMlsProvider::new(txn.as_mut());
            match self.mls_group.process_message(&provider, message) {
                Ok(processed_message) => {
                    // Processes app data updates in the message, if any.
                    let processed_message =
                        resolve_partial_commit(&self.mls_group, &provider, processed_message)?;
                    ensure_no_partial_membership_change(&self.mls_group, &processed_message)?;
                    processed_message
                }
                Err(error) => return self.handle_process_message_error(error),
            }
        };
        self.post_process_message(
            txn,
            api_clients,
            own_user_credential,
            processed_message,
            None,
        )
        .await
    }

    async fn post_process_message(
        &mut self,
        txn: &mut WriteDbTransaction<'_>,
        api_clients: &ApiClients,
        own_user_credential: &UserCredential,
        processed_message: ProcessedMessage,
        pq_processed_message: Option<&ProcessedMessage>,
    ) -> Result<ProcessMessageResult> {
        let post_process_state = match processed_message.content() {
            // For now, we only care about commits.
            ProcessedMessageContent::ExternalJoinProposalMessage(_) => {
                bail!(NewMemberProposalRejected)
            }
            ProcessedMessageContent::ApplicationMessage(_) => {
                debug!("process application message");
                return Ok(ProcessMessageResult::Processed(Box::new(
                    ProcessMessageProcessed {
                        processed_message,
                        we_were_removed: false,
                        profile_infos: Vec::new(),
                        connection_request_effects: ConnectionRequestEffects::default(),
                    },
                )));
            }
            ProcessedMessageContent::ProposalMessage(_proposal) => {
                // Proposals are just returned and can then be added to the
                // proposal store after the caller has inspected them.
                let Sender::Member(sender_index) = processed_message.sender() else {
                    bail!("Invalid sender type.")
                };

                // TODO: Room policy checks?

                PostProcessState {
                    sender_index: *sender_index,
                    we_were_removed: false,
                    encrypted_profile_infos: Vec::new(),
                    connection_request_effects: ConnectionRequestEffects::default(),
                }
            }
            ProcessedMessageContent::StagedCommitMessage(_) => {
                self.post_process_staged_commit(
                    txn,
                    api_clients,
                    own_user_credential,
                    &processed_message,
                    pq_processed_message,
                )
                .await?
            }
            ProcessedMessageContent::OwnPendingCommit => {
                // Our own commit was echoed back to us: openmls matched it
                // against our pending commit.
                PostProcessState {
                    sender_index: self.mls_group.own_leaf_index(),
                    we_were_removed: false,
                    encrypted_profile_infos: Vec::new(),
                    connection_request_effects: ConnectionRequestEffects::default(),
                }
            }
            ProcessedMessageContent::OwnPrivateMessage => {
                return Ok(ProcessMessageResult::Ignored);
            }
            ProcessedMessageContent::UnresolvedAppDataCommit(_) => {
                error!(
                    "Unexpected UnresolvedAppDataCommit in commit message, \
                    should have been resolved before"
                );
                return Ok(ProcessMessageResult::Ignored);
            }
        };

        // Check that the signature keys of the sender match
        //
        // Skip this check for external-commit senders (resync, join connection group). Their leaf
        // is not visible in the live tree until the commit is merged; `post_process_staged_commit`
        // checks the update-path leaf keys instead.
        if !matches!(processed_message.sender(), Sender::NewMemberCommit) {
            self.verify_pq_signature_key_at(post_process_state.sender_index)?;
        }

        // Decrypt any user profile keys
        let profile_infos = post_process_state
            .encrypted_profile_infos
            .into_iter()
            .map(|(user_credential, encrypted_user_profile_key)| {
                let user_profile_key = UserProfileKey::decrypt(
                    self.identity_link_wrapper_key(),
                    &encrypted_user_profile_key,
                    user_credential.user_id(),
                )?;
                Ok((user_credential, user_profile_key))
            })
            .collect::<Result<Vec<_>>>()?;

        Ok(ProcessMessageResult::Processed(Box::new(
            ProcessMessageProcessed {
                processed_message,
                we_were_removed: post_process_state.we_were_removed,
                profile_infos,
                connection_request_effects: post_process_state.connection_request_effects,
            },
        )))
    }

    async fn post_process_staged_commit(
        &mut self,
        txn: &mut WriteDbTransaction<'_>,
        api_clients: &ApiClients,
        own_user_credential: &UserCredential,
        processed_message: &ProcessedMessage,
        pq_processed_message: Option<&ProcessedMessage>,
    ) -> Result<PostProcessState> {
        let group_id = self.group_id().clone();

        let staged_commit = expect_staged_commit(processed_message)?;
        let pq_staged_commit = pq_processed_message.map(expect_staged_commit).transpose()?;

        // The self-group flag is set at group creation and must never change. Reject any commit
        // whose proposals (AppDataUpdate or GroupContextExtensions) would toggle it.
        ensure_self_group_flag_unchanged(&self.mls_group, staged_commit)?;
        if let (Some(pq_group), Some(pq_staged_commit)) = (self.pq.as_ref(), pq_staged_commit) {
            ensure_self_group_flag_unchanged(&pq_group.mls_group, pq_staged_commit)?;
        }

        // For an external commit (resync, join connection group), the sender's new leaf lives in
        // the commit's update path and is not visible in the live tree until the commit is merged.
        // Bind the T and PQ legs here, regardless of which AAD payload the commit carries.
        if let Sender::NewMemberCommit = processed_message.sender() {
            let t_leaf_key = staged_commit
                .update_path_leaf_node()
                .context("Could not find sender leaf node")?
                .signature_key();
            verify_pq_update_path_signature_key(t_leaf_key, pq_staged_commit)?;
        }

        let sender_index = match processed_message.sender() {
            Sender::Member(index) => index.to_owned(),
            Sender::NewMemberCommit => self.mls_group.ext_commit_sender_index(staged_commit)?,
            Sender::External(_) | Sender::NewMemberProposal => {
                bail!("Invalid sender type.")
            }
        };

        // Self-group message phase. This must run before the pending-op discard
        // below so the pending setting changes and token seed proposals are
        // reconciled against what this commit carried before the outbound
        // service can re-issue them.
        let mut connection_request_effects = ConnectionRequestEffects::default();
        if self.is_self_group() {
            ensure_self_group_commit(
                &self.mls_group,
                processed_message,
                self.pq.as_ref().map(|pq| &pq.mls_group),
                pq_staged_commit,
            )?;
            let payload = self.extract_self_group_messages(txn, staged_commit).await;
            if !payload.is_empty() {
                // Own echo: the DS fanned our own commit back while our pending
                // commit was already gone.
                let own_echo = sender_index == self.mls_group().own_leaf_index();
                connection_request_effects =
                    apply_self_group_payload(txn, &payload, own_echo).await?;
            }
        }

        self.discard_pending_commit_and_operations(txn, &group_id, staged_commit)
            .await?;

        // Process a sibling's key package upload announcement (self-group
        // only), if any. Errors are logged and swallowed: the commit itself
        // is valid and must be merged, otherwise the group falls permanently
        // behind the DS.
        if let Err(error) = self
            .process_vc_key_package_upload_aad(txn, processed_message, sender_index)
            .await
        {
            error!(%error, "Failed to process sibling key package upload");
        }

        let sender_credential = LeafCredential::from_credential(processed_message.credential())?;

        // StagedCommitMessage Phase 1: Process the proposals.
        let removed_by_proposal =
            self.process_remove_proposals(staged_commit, &sender_credential)?;

        // Phase 2: Process the AAD payload.
        let aad_result = self
            .process_aad_payload(
                txn,
                api_clients,
                own_user_credential,
                processed_message,
                pq_staged_commit,
                sender_credential,
            )
            .await?;

        // We were removed (or the group was deleted) if either the proposals or
        // the AAD payload indicated so.
        let we_were_removed = removed_by_proposal || aad_result.we_were_removed;

        Ok(PostProcessState {
            sender_index,
            we_were_removed,
            encrypted_profile_infos: aad_result.encrypted_profile_infos,
            connection_request_effects,
        })
    }

    /// Discard our local pending commit and reconcile any pending chat
    /// operation for this group against the incoming commit.
    ///
    /// A pending non-leave operation is deleted. For a settings update this
    /// only drops the send attempt whose staged commit just became stale: the
    /// pending [`SettingChanges`] survive and the outbound service re-issues a
    /// fresh commit from them. A leave operation is deleted only if this
    /// commit carries our own self-remove.
    pub(crate) async fn discard_pending_commit_and_operations(
        &mut self,
        txn: &mut WriteDbTransaction<'_>,
        group_id: &GroupId,
        staged_commit: &StagedCommit,
    ) -> Result<()> {
        self.discard_pending_commit(&mut *txn).await?;
        // Processing a commit in this group proves the group is in sync, so
        // this also clears a `failed` entry
        Resync::remove(&mut *txn, group_id).await?;
        if let Some(operation) =
            PendingChatOperation::load_operation_by_group_id(&mut *txn, group_id).await?
        {
            let commit_contains_our_self_remove = staged_commit.queued_proposals().any(|p| {
                let Sender::Member(proposal_sender_index) = p.sender() else {
                    return false;
                };
                matches!(p.proposal(), Proposal::SelfRemove)
                    && proposal_sender_index == &self.mls_group().own_leaf_index()
            });
            if !operation.is_leave() || commit_contains_our_self_remove {
                PendingChatOperation::discard(txn, group_id, &operation).await?;
            }
        }
        Ok(())
    }

    #[instrument(skip_all, fields(group_id = ?self.group_id()))]
    pub(crate) async fn process_apq_message(
        &mut self,
        txn: &mut WriteDbTransaction<'_>,
        api_clients: &ApiClients,
        own_user_credential: &UserCredential,
        message: impl Into<ApqProtocolMessage>,
    ) -> Result<ProcessMessageResult> {
        match self.legs() {
            Ok(GroupLegs::Apq) => {}
            Ok(GroupLegs::T) => bail!("APQ message for a non-APQ group"),
            Err(InconsistentGroupLegs::MissingPq) => {
                // The local PQ group state is missing, e.g. because a legacy T-only resync dropped
                // it. We can't process any APQ message in this state, but a resync restores both
                // legs.
                warn!("No local PQ group state; a resync is required");
                return Ok(ProcessMessageResult::ResyncRequired(
                    ResyncReason::MissingPqGroupState,
                ));
            }
            Err(error @ InconsistentGroupLegs::PqLegWithoutInfo) => return Err(error.into()),
        }

        let message: ApqProtocolMessage = message.into();
        let is_handshake = message.t_protocol_message().is_handshake_message();
        let (t_mls_group, pq_mls_group) = self.apq_mls_groups_mut()?;
        let epoch_check = EpochCheck::apq(
            EpochCheck::new(is_handshake, message.t_epoch(), t_mls_group.epoch()),
            EpochCheck::new(is_handshake, message.pq_epoch(), pq_mls_group.epoch()),
        );
        if let Some(result) = epoch_check.into_skipped_result() {
            return Ok(result);
        }

        let (t_mls_group, pq_mls_group) = self.apq_mls_groups_mut()?;

        let ApqProcessedMessage {
            t_message,
            pq_message,
        } = match ApqMlsGroupMut::from_groups(t_mls_group, pq_mls_group).process_message(
            &AirOpenMlsProvider::new(txn.as_mut()),
            message,
            |_, _| true, // PQ-credential is always empty
        ) {
            Ok(processed_message) => processed_message,
            Err(ApqProcessMessageError::Processing(error)) => {
                return self.handle_process_message_error(error);
            }
            Err(error) => return Err(error).context("Failed to process APQ message"),
        };

        // The PQ message carries no Air-level semantics, so the only post-processing we need to do
        // is on the t-message.
        let res = Self::post_process_message(
            self,
            txn,
            api_clients,
            own_user_credential,
            t_message,
            Some(&pq_message),
        )
        .await?;

        // Merge the PQ staged commit or proposal (self-remove)
        match pq_message.into_content() {
            ProcessedMessageContent::StagedCommitMessage(pq_staged_commit) => {
                let provider = AirOpenMlsProvider::new(txn.as_mut());
                self.pq
                    .as_mut()
                    .context("logic error: no PQ group")?
                    .mls_group
                    .merge_staged_commit(&provider, *pq_staged_commit)?;
            }
            ProcessedMessageContent::ProposalMessage(pq_queue_proposal) => {
                let provider = AirOpenMlsProvider::new(txn.as_mut());
                self.pq
                    .as_mut()
                    .context("logic error: no PQ group")?
                    .mls_group
                    .store_pending_proposal(provider.storage(), *pq_queue_proposal)?;
            }
            _ => (),
        }

        Ok(res)
    }

    /// Maps recoverable message processing errors to a result, fails otherwise.
    fn handle_process_message_error(
        &self,
        error: ProcessMessageError<sqlx::Error>,
    ) -> Result<ProcessMessageResult> {
        match error {
            ProcessMessageError::InvalidCommit(StageCommitError::VirtualClientsError(
                error @ (VirtualClientsError::MissingDerivationEpochState
                | VirtualClientsError::MissingOperationTree
                | VirtualClientsError::OperationGenerationConsumed
                | VirtualClientsError::OperationGenerationTooDistant),
            )) => {
                // The commit was not built against a virtual client derivation epoch we hold.
                // Only a resync can get us back onto the same shared leaf.
                error!(
                    %error,
                    "Cannot follow a virtual-client commit onto our shared leaf"
                );
                Ok(ProcessMessageResult::ResyncRequired(
                    ResyncReason::VirtualClientDesync,
                ))
            }
            ProcessMessageError::ValidationError(ValidationError::UnableToDecrypt(
                MessageDecryptionError::SecretTreeError(SecretTreeError::SecretReuseError),
            )) if self.own_leaf_is_virtual_client() => {
                debug!("Ignoring our own echoed application message");
                Ok(ProcessMessageResult::Ignored)
            }
            error => bail!("Could not process message: {error:?}"),
        }
    }
}

/// Helper to process incoming messages, based on the message type and the epoch
/// of the message.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum EpochCheck {
    /// Full processing.
    Process,
    /// Ignore commits or proposals from a past epochs.
    Ignore,
    /// The message is from an epoch we have not reached.
    Resync,
}

impl EpochCheck {
    fn new(is_handshake: bool, message_epoch: GroupEpoch, group_epoch: GroupEpoch) -> Self {
        if message_epoch > group_epoch {
            Self::Resync
        } else if message_epoch < group_epoch && is_handshake {
            // Application messages from past epochs are fine, openmls keeps
            // their secrets for a few epochs.
            Self::Ignore
        } else {
            Self::Process
        }
    }

    /// Combines the checks of the two legs of an APQ message. A stale T leg
    /// makes the message a duplicate. Any other mismatch means we missed a
    /// commit or the local legs diverged.
    fn apq(t: Self, pq: Self) -> Self {
        match (t, pq) {
            (Self::Ignore, Self::Process | Self::Ignore) => Self::Ignore,
            (Self::Process, Self::Process) => Self::Process,
            (Self::Process, Self::Ignore)
            | (Self::Process | Self::Ignore, Self::Resync)
            | (Self::Resync, Self::Process | Self::Ignore | Self::Resync) => Self::Resync,
        }
    }

    /// Converts the epoch check into a processing result.
    fn into_skipped_result(self) -> Option<ProcessMessageResult> {
        match self {
            Self::Process => None,
            Self::Ignore => Some(ProcessMessageResult::Ignored),
            Self::Resync => Some(ProcessMessageResult::ResyncRequired(
                ResyncReason::FutureEpoch,
            )),
        }
    }
}

/// Verify that merging `staged_commit` keeps the self-group flag in the group context unchanged.
/// The flag is fixed at group creation.
fn ensure_self_group_flag_unchanged(
    mls_group: &MlsGroup,
    staged_commit: &StagedCommit,
) -> Result<()> {
    ensure!(
        GroupAppData::is_self_group_context(staged_commit.group_context().extensions())
            == GroupAppData::is_self_group_context(mls_group.extensions()),
        "commit would toggle the self-group flag"
    );
    Ok(())
}

/// Rejects a commit without a PQ part that changes the membership of an APQ group.
///
/// Mirrors the DS check: such a commit can only be a PARTIAL self-update.
fn ensure_no_partial_membership_change(
    mls_group: &MlsGroup,
    message: &ProcessedMessage,
) -> Result<()> {
    let ProcessedMessageContent::StagedCommitMessage(staged_commit) = message.content() else {
        return Ok(());
    };
    let is_apq = ApqInfo::from_extensions(mls_group.extensions())
        .ok()
        .flatten()
        .is_some();
    if !is_apq {
        return Ok(());
    }
    let changes_membership = staged_commit.add_proposals().next().is_some()
        || staged_commit
            .queued_proposals()
            .any(|p| removed_client(p).is_some());
    ensure!(
        !changes_membership,
        "commit without PQ part changes the membership of an APQ group"
    );
    Ok(())
}

/// Extract the staged commit from a processed message. Errors if the message
/// is not a staged commit message.
fn expect_staged_commit(processed_message: &ProcessedMessage) -> Result<&StagedCommit> {
    let ProcessedMessageContent::StagedCommitMessage(staged_commit) = processed_message.content()
    else {
        bail!("Expected a StagedCommitMessage");
    };
    Ok(staged_commit)
}

#[cfg(test)]
mod tests {
    use super::*;

    const HANDSHAKE: bool = true;
    const APPLICATION: bool = false;

    fn check(is_handshake: bool, message_epoch: u64, group_epoch: u64) -> EpochCheck {
        EpochCheck::new(
            is_handshake,
            GroupEpoch::from(message_epoch),
            GroupEpoch::from(group_epoch),
        )
    }

    #[test]
    fn handshake_message_is_only_processed_at_the_current_epoch() {
        assert_eq!(check(HANDSHAKE, 0, 1), EpochCheck::Ignore);
        assert_eq!(check(HANDSHAKE, 4, 5), EpochCheck::Ignore);
        assert_eq!(check(HANDSHAKE, 5, 5), EpochCheck::Process);
        assert_eq!(check(HANDSHAKE, 6, 5), EpochCheck::Resync);
    }

    #[test]
    fn application_message_from_a_past_epoch_is_processed() {
        assert_eq!(check(APPLICATION, 0, 5), EpochCheck::Process);
        assert_eq!(check(APPLICATION, 4, 5), EpochCheck::Process);
        assert_eq!(check(APPLICATION, 5, 5), EpochCheck::Process);
        assert_eq!(check(APPLICATION, 6, 5), EpochCheck::Resync);
    }

    #[test]
    fn apq_check_resyncs_on_a_future_leg_and_otherwise_follows_a_stale_t_leg() {
        use EpochCheck::{Ignore, Process, Resync};
        let cases = [
            (Process, Process, Process),
            (Process, Ignore, Resync),
            (Process, Resync, Resync),
            (Ignore, Process, Ignore),
            (Ignore, Ignore, Ignore),
            (Ignore, Resync, Resync),
            (Resync, Process, Resync),
            (Resync, Ignore, Resync),
            (Resync, Resync, Resync),
        ];
        for (t, pq, expected) in cases {
            assert_eq!(EpochCheck::apq(t, pq), expected, "t: {t:?}, pq: {pq:?}");
        }
    }
}
