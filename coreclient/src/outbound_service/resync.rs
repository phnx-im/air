// SPDX-FileCopyrightText: 2025 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

use std::{
    collections::{HashMap, HashSet},
    fmt,
    str::FromStr,
};

use aircommon::{
    credentials::{LeafCredential, UserCredential, keys::LeafSigningKeyRef},
    crypto::aead::keys::{GroupStateEarKey, IdentityLinkWrapperKey},
    identifiers::{QualifiedGroupId, UserId},
    messages::{
        client_as::EncryptedFriendshipPackage, client_ds::AadPayload,
        client_ds_out::ExternalCommitInfoIn,
    },
    time::TimeStamp,
};
use airprotos::client::app_data::ClientAppData;
use anyhow::{Context, Result, anyhow, bail, ensure};
use apqmls::commit_builder::ApqCommitMessageBundle;
use chrono::{DateTime, Utc};
use openmls::{
    group::GroupId,
    prelude::{Credential, LeafNode, LeafNodeIndex, MlsMessageOut},
};
use tokio_util::sync::CancellationToken;
use tracing::{Instrument, debug, error, info, info_span, warn};
use uuid::Uuid;

use crate::{
    Chat, ChatId, ChatMessage, ChatMuted, ChatStatus, Contact, SystemMessage,
    chats::outgoing_requests::{self, OutgoingRequest},
    clients::{
        CoreUser,
        api_clients::ApiClients,
        multi_device::{ConnectionContact, HigherLevelGroup},
        own_client_info::OwnClientInfo,
    },
    db::access::{WriteConnection, WriteDbTransaction},
    groups::{
        DecryptedProfileInfos, Group, GroupClosed, ProfileInfo, handle_group_not_found_on_ds,
        self_group::SelfGroup,
    },
    job::{operation::OperationData, profile::FetchUserProfileOperation, recoverable::Recoverable},
    outbound_service::{
        OutboundServiceContext,
        account_deletion::AccountDeletion,
        error::{OutboundServiceError, is_ds_not_found_error},
        retry::{RetryDecision, RetryPolicy},
    },
};

/// Tears down a group whose group context carries a tombstone as if the DS
/// returns "group not found". Also announces the deletion in the chat. An
/// outgoing request that went to a contact ends with a record of that instead,
/// see [`outgoing_requests::close_if_already_connected`].
///
/// A closed self group means that the account is deleted, see
/// [`AccountDeletion::self_group_closed`].
async fn handle_group_closed(
    txn: &mut WriteDbTransaction<'_>,
    group_id: &GroupId,
    closed: &GroupClosed,
) -> Result<()> {
    if OwnClientInfo::is_own_self_group(&mut *txn, group_id).await? {
        AccountDeletion::self_group_closed(&mut *txn).await?;
    }
    if let Some(mut chat) = Chat::load_by_group_id(&mut *txn, group_id).await?
        && !chat.status().is_inactive()
    {
        let at = closed.tombstone.timestamp.unwrap_or_else(TimeStamp::now);
        let already_connected = outgoing_requests::close_if_already_connected(
            txn,
            &mut chat,
            Some(&closed.tombstone),
            &closed.closer,
            at,
        )
        .await?;
        if !already_connected {
            ChatMessage::new_system_message(
                chat.id(),
                at,
                SystemMessage::DeleteGroup(closed.closer.clone()),
            )
            .store(&mut *txn)
            .await?;
        }
    }
    handle_group_not_found_on_ds(txn, group_id).await
}

/// Why a group is being resynced.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ResyncReason {
    /// We missed a commit.
    FutureEpoch,
    /// The local PQ leg of an APQ group is gone.
    MissingPqGroupState,
    /// Commit built against a derivation epoch we do not hold.
    VirtualClientDesync,
    /// Requested by the user.
    Manual,
    /// Onboarding a freshly linked device into a higher-level group.
    Onboarding,
    /// Joining a connection group a sibling device already joined on accept.
    SiblingAccepted,
    /// Stands in for an older client, which resynced onto a per-device leaf
    /// whenever its local leaf was one.
    #[cfg(any(test, feature = "test_utils"))]
    PerDeviceLeaf,
}

impl ResyncReason {
    fn as_str(&self) -> &'static str {
        match self {
            Self::FutureEpoch => "future_epoch",
            Self::MissingPqGroupState => "missing_pq_group_state",
            Self::VirtualClientDesync => "virtual_client_desync",
            Self::Manual => "manual",
            Self::Onboarding => "onboarding",
            Self::SiblingAccepted => "sibling_accepted",
            #[cfg(any(test, feature = "test_utils"))]
            Self::PerDeviceLeaf => "per_device_leaf",
        }
    }
}

impl FromStr for ResyncReason {
    type Err = anyhow::Error;

    fn from_str(s: &str) -> Result<Self> {
        Ok(match s {
            "future_epoch" => Self::FutureEpoch,
            "missing_pq_group_state" => Self::MissingPqGroupState,
            "virtual_client_desync" => Self::VirtualClientDesync,
            "manual" => Self::Manual,
            "onboarding" => Self::Onboarding,
            "sibling_accepted" => Self::SiblingAccepted,
            #[cfg(any(test, feature = "test_utils"))]
            "per_device_leaf" => Self::PerDeviceLeaf,
            _ => bail!("Invalid resync reason: {s}"),
        })
    }
}

impl fmt::Display for ResyncReason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// State of a queue entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResyncStatus {
    Pending,
    /// Cleared only by a manual resync or a processed commit.
    Failed,
}

impl ResyncStatus {
    fn as_str(&self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Failed => "failed",
        }
    }
}

impl FromStr for ResyncStatus {
    type Err = anyhow::Error;

    fn from_str(s: &str) -> Result<Self> {
        Ok(match s {
            "pending" => Self::Pending,
            "failed" => Self::Failed,
            _ => bail!("Invalid resync status: {s}"),
        })
    }
}

impl fmt::Display for ResyncStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// The queue entry of a group, rendered for the debug screen.
#[derive(Debug, Clone)]
pub struct ResyncDebugInfo {
    pub status: String,
    pub reason: String,
    pub attempts: u32,
    pub not_before: Option<String>,
    pub last_error: Option<String>,
}

pub(crate) struct Resync {
    /// `None` while onboarding an emulator client into a higher-level group:
    /// there is no chat to point at yet, since it is created together with the
    /// group the external commit joins.
    pub(crate) chat_id: Option<ChatId>,
    pub(crate) group_id: GroupId,
    pub(crate) pq_group_id: Option<GroupId>,
    pub(crate) group_state_ear_key: GroupStateEarKey,
    pub(crate) identity_link_wrapper_key: IdentityLinkWrapperKey,
    /// The leaf the external commit evicts. When onboarding an emulator client
    /// this is the virtual client's prior membership, currently operated by a
    /// sibling emulator, rather than a leaf of our own.
    pub(crate) original_leaf_index: LeafNodeIndex,
    /// Whether this resync onboards an emulator client into a higher-level group,
    /// i.e. takes over a leaf shared with sibling emulator clients. It then waits
    /// for the self group.
    ///
    /// Any resync may install a shared leaf, see [`Resync::vc_emulation_group`].
    pub(crate) shares_vc_leaf: bool,
    /// The contact to create alongside the chat when this resync onboards into a
    /// connection group.
    pub(crate) connection_contact: Option<ConnectionContact>,
    /// The request to recreate when this resync onboards into the connection
    /// group of an unanswered outgoing request.
    pub(crate) outgoing_request: Option<OutgoingRequest>,
    /// The friendship package of the recipient's join, if the recipient
    /// accepted [`Self::outgoing_request`] before this resync onboards.
    pub(crate) accepted_friendship_package: Option<EncryptedFriendshipPackage>,
    pub(crate) reason: ResyncReason,
    /// How many server errors and deferrals this entry has collected so far.
    pub(crate) attempts: u32,
}

impl Resync {
    pub(crate) fn for_group(chat_id: ChatId, group: &Group, reason: ResyncReason) -> Self {
        Self {
            chat_id: Some(chat_id),
            group_id: group.group_id().clone(),
            pq_group_id: group.pq_group_id(),
            group_state_ear_key: group.group_state_ear_key().clone(),
            identity_link_wrapper_key: group.identity_link_wrapper_key().clone(),
            original_leaf_index: group.own_index(),
            shares_vc_leaf: false,
            connection_contact: None,
            outgoing_request: None,
            accepted_friendship_package: None,
            reason,
            attempts: 0,
        }
    }

    pub(crate) fn for_sibling_accept(
        chat_id: ChatId,
        group_id: GroupId,
        pq_group_id: Option<GroupId>,
        group_state_ear_key: GroupStateEarKey,
        identity_link_wrapper_key: IdentityLinkWrapperKey,
        original_leaf_index: LeafNodeIndex,
    ) -> Self {
        Self {
            chat_id: Some(chat_id),
            group_id,
            pq_group_id,
            group_state_ear_key,
            identity_link_wrapper_key,
            original_leaf_index,
            shares_vc_leaf: true,
            connection_contact: None,
            outgoing_request: None,
            accepted_friendship_package: None,
            reason: ResyncReason::SiblingAccepted,
            attempts: 0,
        }
    }
}

impl CoreUser {
    pub async fn enqueue_group_resync(&self, chat_id: ChatId) -> anyhow::Result<()> {
        let group = Group::load_with_chat_id(self.db().read().await?, chat_id)
            .await?
            .context("group not found")?;

        let resync = Resync::for_group(chat_id, &group, ResyncReason::Manual);

        resync.enqueue_or_reset(self.db().write().await?).await?;

        self.outbound_service().notify_work();

        Ok(())
    }

    /// Onboard this emulator client into every higher-level group the virtual
    /// client is already a member of, using variant B (external commit) of the
    /// mls-virtual-clients draft: queue a resync that evicts the virtual
    /// client's prior membership and re-joins on a leaf derived from the shared
    /// emulation epoch.
    ///
    /// Returns the number of groups queued. The external commits themselves run
    /// in the outbound service, which retries each one independently, so a group
    /// that is momentarily unreachable does not block linking.
    pub(crate) async fn enqueue_vc_onboarding(
        txn: &mut WriteDbTransaction<'_>,
        groups: Vec<HigherLevelGroup>,
    ) -> anyhow::Result<usize> {
        let mut queued = 0;
        for group in groups {
            let HigherLevelGroup {
                group_id,
                pq_group_id,
                group_state_ear_key,
                identity_link_wrapper_key,
                vc_leaf_index,
                connection,
                outgoing_request,
                muted_until,
            } = group;

            let resync = Resync {
                chat_id: None,
                group_id,
                pq_group_id,
                group_state_ear_key,
                identity_link_wrapper_key,
                original_leaf_index: LeafNodeIndex::new(vc_leaf_index),
                shares_vc_leaf: true,
                connection_contact: connection,
                outgoing_request,
                accepted_friendship_package: None,
                reason: ResyncReason::Onboarding,
                attempts: 0,
            };

            resync.enqueue(&mut *txn).await?;
            Resync::record_mute(&mut *txn, &resync.group_id, muted_until).await?;
            queued += 1;
        }

        Ok(queued)
    }
}

impl OutboundServiceContext {
    /// Drains the resync queue.
    ///
    /// Server errors count towards [`RetryPolicy::RESYNC`] and self-group leaves without a signed
    /// credential towards [`RetryPolicy::UNSIGNED_SELF_GROUP_LEAF`], each with backoff. Then the
    /// entry is marked `failed` until a manual resync or a processed commit clears it. Other
    /// errors retry on the next run.
    pub(super) async fn perform_queued_resyncs(
        &self,
        run_token: &CancellationToken,
    ) -> Result<(), OutboundServiceError> {
        // Used to identify locked receipts by this task
        let task_id = Uuid::new_v4();
        loop {
            if run_token.is_cancelled() {
                return Ok(()); // the task is being stopped
            }

            let now = Utc::now();
            let Some(resync) = self
                .db
                .with_write_transaction(async |txn| Resync::dequeue(txn, task_id, now).await)
                .await
                .map_err(OutboundServiceError::fatal)?
            else {
                return Ok(());
            };

            let span = info_span!(
                "resync",
                chat_id = ?resync.chat_id,
                group_id = ?resync.group_id,
                reason = %resync.reason,
                attempt = resync.attempts + 1,
            );
            self.perform_resync(resync, now).instrument(span).await?;
        }
    }

    /// Performs a single dequeued resync and records its outcome in the queue.
    async fn perform_resync(
        &self,
        resync: Resync,
        now: DateTime<Utc>,
    ) -> Result<(), OutboundServiceError> {
        info!("Performing resync");

        let group_id = resync.group_id.clone();
        let attempts = resync.attempts;

        // The self group is rejoined with the per-device self-group key, all other groups with the
        // user key.
        let signer = match self.signer_for_group(&group_id).await {
            Ok(signer) => signer,
            Err(error) => {
                error!(%error, "Failed to get signer for group");
                return Ok(());
            }
        };

        let result = {
            let mut connection = self.db.write().await?;
            let result = resync
                .create_and_send_commit(
                    &mut connection,
                    &self.api_clients,
                    signer.as_ref(),
                    self.signing_key().credential(),
                )
                .await;
            if let Ok(Some((chat_id, _))) = &result {
                Resync::remove(&mut connection, &group_id).await?;
                connection.notifier().update(*chat_id);
                // TODO: Schedule a job here that deals with fetching profile infos in the
                // background.
            }
            result
        };

        let profile_infos = match result {
            Ok(Some((_, profile_infos))) => {
                info!("Resync succeeded");
                profile_infos
            }
            // We are not a member anymore, which was already handled inside.
            Ok(None) => return Ok(()),
            // Leave the entry untouched and retry in a later run
            Err(
                error @ (OutboundServiceError::NetworkError
                | OutboundServiceError::RateLimited { .. }),
            ) => {
                warn!(%error, "Resync failed; retrying later");
                return Err(error);
            }
            Err(OutboundServiceError::Fatal(error)) => {
                if let Some(closed) = error.downcast_ref::<GroupClosed>() {
                    info!("Group was closed while out of sync; tearing down its MLS state");
                    self.db
                        .with_write_transaction(async |txn| {
                            handle_group_closed(txn, &group_id, closed).await
                        })
                        .await
                        .map_err(OutboundServiceError::fatal)?;
                    return Ok(());
                }

                if is_ds_not_found_error(&error) {
                    error!(%error, "Group not found on DS during resync; tearing down group");
                    self.db
                        .with_write_transaction(async |txn| {
                            handle_group_not_found_on_ds(txn, &group_id).await
                        })
                        .await
                        .map_err(OutboundServiceError::fatal)?;
                    return Ok(());
                }

                error!(%error, "Resync failed permanently; giving up");
                Resync::mark_failed(self.db.write().await?, &group_id, &error.to_string()).await?;
                return Ok(());
            }
            Err(OutboundServiceError::Recoverable(error)) => {
                let policy = if error.error.is::<UnsignedSelfGroupLeaf>() {
                    RetryPolicy::UNSIGNED_SELF_GROUP_LEAF
                } else {
                    RetryPolicy::RESYNC
                };
                match policy.decide(error.cause, attempts) {
                    RetryDecision::Retry => {
                        warn!(%error, "Resync failed; retrying later");
                    }
                    RetryDecision::Backoff { attempts, retry_in } => {
                        warn!(%error, ?retry_in, "Resync failed; retrying later");
                        Resync::record_failed_attempt(
                            self.db.write().await?,
                            &group_id,
                            attempts,
                            now + retry_in,
                            &error.to_string(),
                        )
                        .await?;
                    }
                    RetryDecision::GiveUp => {
                        error!(%error, "Resync failed permanently; giving up");
                        Resync::mark_failed(self.db.write().await?, &group_id, &error.to_string())
                            .await?;
                    }
                }
                return Ok(());
            }
        };

        let mut connection = self.db.write().await?;
        for ProfileInfo {
            user_credential,
            user_profile_key,
        } in profile_infos.members
        {
            if let Err(error) = FetchUserProfileOperation::new(user_credential, user_profile_key)
                .into_operation()
                .enqueue(&mut connection)
                .await
            {
                error!(%error, "Failed to enqueue fetch profile operation");
            }
        }

        Ok(())
    }
}

impl Resync {
    /// Resync using an external commit.
    ///
    /// Returns the chat the resync applies to, which for an onboarding resync is
    /// only created here, once the commit has been accepted. Returns `None` when
    /// the server has no leaf of ours in the group, i.e. we were removed: the
    /// chat is then marked inactive and the resync dropped.
    async fn create_and_send_commit(
        self,
        mut connection: impl WriteConnection,
        api_clients: &ApiClients,
        signer: LeafSigningKeyRef<'_>,
        own_user_credential: &UserCredential,
    ) -> Result<Option<(ChatId, DecryptedProfileInfos)>, OutboundServiceError> {
        let shares_vc_leaf = self.shares_vc_leaf;
        if shares_vc_leaf && SelfGroup::load(&mut connection).await?.is_none() {
            return Err(OutboundServiceError::Recoverable(Recoverable::deferred(
                anyhow!(
                    "self group not joined yet; deferring onboarding of group {:?}",
                    self.group_id
                ),
            )));
        }
        let external_commit_info = self.fetch_group_info(api_clients).await?;
        Box::pin(self.create_and_send_commit_with_info(
            connection,
            api_clients,
            signer,
            own_user_credential,
            external_commit_info,
        ))
        .await
    }

    /// Same as [`Self::create_and_send_commit`] but with already fetched external commit info.
    pub(crate) async fn create_and_send_commit_with_info(
        mut self,
        mut connection: impl WriteConnection,
        api_clients: &ApiClients,
        signer: LeafSigningKeyRef<'_>,
        own_user_credential: &UserCredential,
        external_commit_info: ExternalCommitInfoIn,
    ) -> Result<Option<(ChatId, DecryptedProfileInfos)>, OutboundServiceError> {
        let shares_vc_leaf = self.shares_vc_leaf;
        let existing_chat_id = self.chat_id;
        let group_id = self.group_id.clone();
        let original_leaf_index = self.resolve_original_leaf_index(&external_commit_info, signer);
        let connection_contact = self.connection_contact.take();
        let outgoing_request = self.outgoing_request.take();
        let accepted_friendship_package = self.accepted_friendship_package.take();
        let ds_timestamp = TimeStamp::now();

        let mut txn = connection.begin().await?;
        let joined = Box::pin(self.create_commit(
            &mut txn,
            api_clients,
            signer,
            own_user_credential,
            external_commit_info,
        ))
        .await;

        let Some(original_leaf_index) = original_leaf_index else {
            // If we don't have a leaf in that group anymore, either the group was closed, or we
            // were removed. As soon as OpenMLS allows us to verify the group info prior to actually
            // joining, we can check for the tombstone before actually trying to join.
            if let Err(error) = joined
                && error.is::<GroupClosed>()
            {
                return Err(OutboundServiceError::fatal(error));
            }
            warn!(
                ?group_id,
                "No leaf carries our signature key: not a member of the group (according to the server)"
            );
            // Roll back the join, drop the resync, mark the chat as inactive and delete the
            // group state.
            drop(txn);
            connection
                .with_transaction(async |txn| -> anyhow::Result<()> {
                    handle_group_not_found_on_ds(txn, &group_id).await
                })
                .await
                .map_err(OutboundServiceError::fatal)?;
            return Ok(None);
        };
        let (group, commit, member_profile_infos, members_diff) = joined.map_err(|error| {
            if error.is::<UnsignedSelfGroupLeaf>() {
                OutboundServiceError::Recoverable(Recoverable::deferred(error))
            } else {
                OutboundServiceError::fatal(error)
            }
        })?;

        let (chat_id, chat_created) = match existing_chat_id {
            Some(chat_id) => (chat_id, false),
            None => (
                if let Some(connection_contact) = connection_contact {
                    Self::create_connection_chat(&mut txn, &group, connection_contact)
                        .await
                        .map_err(OutboundServiceError::fatal)?
                } else if let Some(outgoing_request) = outgoing_request {
                    Self::restore_outgoing_request(
                        &mut txn,
                        &group,
                        outgoing_request,
                        accepted_friendship_package,
                        ds_timestamp,
                    )
                    .await
                    .map_err(OutboundServiceError::fatal)?
                } else {
                    Self::create_group_chat(
                        &mut txn,
                        &group,
                        own_user_credential.user_id(),
                        ds_timestamp,
                    )
                    .await
                    .map_err(OutboundServiceError::fatal)?
                },
                true,
            ),
        };
        if chat_created {
            // We read the mute here and not at dequeue. A sibling's change can
            // reach the queue entry in between.
            let muted_until = Resync::recorded_mute(&mut txn, &group_id).await?;
            Chat::set_muted_until(&mut txn, chat_id, muted_until).await?;
        }

        txn.commit().await?;

        Self::send_commit(api_clients, signer, &group, commit, original_leaf_index).await?;

        let res = connection
            .with_transaction(async |txn| -> anyhow::Result<()> {
                if shares_vc_leaf && chat_created {
                    let system_message = ChatMessage::new_system_message(
                        chat_id,
                        ds_timestamp,
                        SystemMessage::Onboarded,
                    );
                    system_message.store(&mut *txn).await?;
                }
                for user_id in members_diff.added {
                    let system_message = ChatMessage::new_system_message(
                        chat_id,
                        ds_timestamp,
                        SystemMessage::Add(None, user_id),
                    );
                    system_message.store(&mut *txn).await?;
                }
                for user_id in members_diff.removed {
                    let system_message = ChatMessage::new_system_message(
                        chat_id,
                        ds_timestamp,
                        SystemMessage::Remove(None, user_id),
                    );
                    system_message.store(&mut *txn).await?;
                }
                Chat::update_status(txn, chat_id, &ChatStatus::Active).await?;
                Ok(())
            })
            .await;
        if let Err(error) = res {
            error!(%error, ?chat_id, "Failed to update chat after accepted resync commit");
        }

        Ok(Some((chat_id, member_profile_infos)))
    }

    /// Create the local chat (and contact) for a connection group we just onboarded into.
    async fn create_connection_chat(
        txn: &mut WriteDbTransaction<'_>,
        group: &Group,
        contact: ConnectionContact,
    ) -> Result<ChatId> {
        let chat =
            Chat::new_onboarding_connection_chat(group.group_id().clone(), contact.user_id.clone());
        chat.store(&mut *txn).await?;

        Contact {
            user_id: contact.user_id,
            wai_ear_key: contact.wai_ear_key,
            friendship_token: contact.friendship_token,
            chat_id: chat.id(),
            supported_features: None,
        }
        .upsert(&mut *txn)
        .await?;

        Ok(chat.id())
    }

    /// Recreate the chat of an outgoing request for a connection group we just
    /// onboarded into, confirmed if the recipient accepted it before.
    async fn restore_outgoing_request(
        txn: &mut WriteDbTransaction<'_>,
        group: &Group,
        request: OutgoingRequest,
        accepted_friendship_package: Option<EncryptedFriendshipPackage>,
        ds_timestamp: TimeStamp,
    ) -> Result<ChatId> {
        let mut chat = request.store(&mut *txn, group, ds_timestamp).await?;
        let Some(friendship_package) = accepted_friendship_package else {
            return Ok(chat.id());
        };

        let system_message =
            outgoing_requests::confirm_missed_join(txn, &mut chat, group, &friendship_package)
                .await?;
        ChatMessage::new_system_message(chat.id(), ds_timestamp, system_message)
            .store(&mut *txn)
            .await?;
        Ok(chat.id())
    }

    /// Create the local chat for a group we just onboarded into.
    async fn create_group_chat(
        txn: &mut WriteDbTransaction<'_>,
        group: &Group,
        own_user_id: &UserId,
        ds_timestamp: TimeStamp,
    ) -> Result<ChatId> {
        let attributes =
            CoreUser::chat_attributes_from_group_data(&mut *txn, group, own_user_id, ds_timestamp)
                .await?;

        let chat = Chat::new_pending_group_chat(group.group_id().clone(), attributes);
        chat.store(&mut *txn).await?;
        Ok(chat.id())
    }

    pub(crate) fn find_own_leaf(
        external_commit_info: &ExternalCommitInfoIn,
        signer: LeafSigningKeyRef<'_>,
    ) -> Option<LeafNodeIndex> {
        Self::own_served_leaf(external_commit_info, signer).map(|(index, _)| index)
    }

    /// The leaf with our signature key in the served tree.
    fn own_served_leaf(
        external_commit_info: &ExternalCommitInfoIn,
        signer: LeafSigningKeyRef<'_>,
    ) -> Option<(LeafNodeIndex, LeafNode)> {
        let signature_key_bytes = signer.verifying_key().as_slice();
        external_commit_info
            .ratchet_tree_in
            .full_leaves()
            .find(|(_, leaf)| leaf.signature_key().as_slice() == signature_key_bytes)
            .map(|(index, leaf)| (index, leaf.clone().into_unchecked()))
    }

    /// The emulation group of the new leaf, `None` for a per-device leaf.
    async fn vc_emulation_group(
        &self,
        txn: &mut WriteDbTransaction<'_>,
        signer: LeafSigningKeyRef<'_>,
        external_commit_info: &ExternalCommitInfoIn,
    ) -> Result<Option<GroupId>> {
        if let LeafSigningKeyRef::SelfGroup(_) = signer {
            return Ok(None);
        }
        #[cfg(any(test, feature = "test_utils"))]
        if self.reason == ResyncReason::PerDeviceLeaf {
            return Ok(None);
        }
        let self_group = SelfGroup::load(&mut *txn).await?;
        let replaces_shared_leaf = Self::own_served_leaf(external_commit_info, signer)
            .is_some_and(|(_, leaf)| ClientAppData::leaf_is_virtual_client(&leaf));
        // The leaf kind is determined by whether the old leaf type is a shared
        // leaf, and by whether we have linked devices. One of the two
        // conditions is enough.
        let shared = self.shares_vc_leaf
            || replaces_shared_leaf
            || self_group
                .as_ref()
                .is_some_and(SelfGroup::has_linked_devices);
        if !shared {
            return Ok(None);
        }
        let self_group = self_group.context("self group not found")?;
        Ok(Some(self_group.group_id().clone()))
    }

    fn resolve_original_leaf_index(
        &self,
        external_commit_info: &ExternalCommitInfoIn,
        signer: LeafSigningKeyRef<'_>,
    ) -> Option<LeafNodeIndex> {
        Self::find_own_leaf(external_commit_info, signer).inspect(|&index| {
            if index != self.original_leaf_index {
                info!(
                    group_id = ?self.group_id,
                    queued = %self.original_leaf_index,
                    resolved = %index,
                    "The leaf to resync moved since the resync was queued"
                );
            }
        })
    }

    async fn fetch_group_info(
        &self,
        api_clients: &ApiClients,
    ) -> Result<ExternalCommitInfoIn, OutboundServiceError> {
        let qgid: QualifiedGroupId = self
            .group_id
            .clone()
            .try_into()
            .map_err(OutboundServiceError::fatal)?;
        let api_client = api_clients
            .get(qgid.owning_domain())
            .map_err(OutboundServiceError::fatal)?;
        api_client
            .ds_external_commit_info(
                self.group_id.clone(),
                self.pq_group_id.clone(),
                &self.group_state_ear_key,
            )
            .await
            .map_err(OutboundServiceError::from)
    }

    async fn create_commit(
        self,
        txn: &mut WriteDbTransaction<'_>,
        // Needs api clients until we can schedule group member authentication
        api_clients: &ApiClients,
        signer: LeafSigningKeyRef<'_>,
        own_user_credential: &UserCredential,
        external_commit_info: ExternalCommitInfoIn,
    ) -> Result<(Group, ResyncCommit, DecryptedProfileInfos, MembersDiff)> {
        // TODO: We should somehow mark the chat as "resyncing" in the DB and
        // reflect that in the UI.

        // Collect members of the group before we delete it.
        let group_before = Group::load(&mut *txn, &self.group_id).await?;
        let members_before: Option<HashSet<UserId>> =
            group_before.as_ref().map(|group| group.members().collect());
        // Make sure our sibling devices have the same keys as before.
        let self_group_keys_before = group_before
            .as_ref()
            .filter(|group| group.is_self_group())
            .map(self_group_leaf_keys)
            .transpose()?;

        let served_leaves_signed = match signer {
            LeafSigningKeyRef::SelfGroup(_) => ensure_served_self_group_leaves_signed(
                external_commit_info
                    .ratchet_tree_in
                    .full_leaves()
                    .map(|(_, leaf)| (leaf.credential(), leaf.signature_key().as_slice())),
                signer.verifying_key().as_slice(),
                own_user_credential,
            ),
            LeafSigningKeyRef::User(_) => Ok(()),
        };

        // Delete any old group states if they exist
        Group::delete_from_db(txn, &self.group_id).await?;

        let vc_group_id = self
            .vc_emulation_group(&mut *txn, signer, &external_commit_info)
            .await?;

        let aad = AadPayload::Resync.into();
        let (group, commit, member_profile_infos) = if self.pq_group_id.is_some() {
            // APQ group
            let (group, bundle, member_profile_infos) = Box::pin(Group::join_apq_group_externally(
                txn,
                api_clients,
                external_commit_info,
                signer,
                own_user_credential,
                self.group_state_ear_key,
                self.identity_link_wrapper_key,
                aad,
                vc_group_id,
                None,
            ))
            .await??;
            (
                group,
                ResyncCommit::PQ(Box::new(bundle)),
                member_profile_infos,
            )
        } else {
            // The self group is always an APQ group, so a T-only resync can never
            // concern it.
            let LeafSigningKeyRef::User(signer) = signer else {
                bail!("self-group signer in a non-APQ resync");
            };
            let (group, commit, group_info, member_profile_infos) = Group::join_group_externally(
                txn,
                api_clients,
                external_commit_info,
                signer,
                self.group_state_ear_key,
                self.identity_link_wrapper_key,
                aad,
                None,
                vc_group_id,
            )
            .await??;
            (
                group,
                ResyncCommit::T(Box::new(ResyncTCommit { commit, group_info })),
                member_profile_infos,
            )
        };

        if let Some(keys_before) = &self_group_keys_before {
            ensure_self_group_keys_kept(keys_before, &self_group_leaf_keys(&group)?)?;
        }
        served_leaves_signed?;

        let members_after: HashSet<UserId> = group.members().collect();
        let diff = members_before
            .map(|before| MembersDiff::compute(before, members_after))
            .unwrap_or_default();

        Ok((group, commit, member_profile_infos, diff))
    }

    async fn send_commit(
        api_clients: &ApiClients,
        signer: LeafSigningKeyRef<'_>,
        group: &Group,
        commit: ResyncCommit,
        original_leaf_index: LeafNodeIndex,
    ) -> Result<(), OutboundServiceError> {
        let qgid: QualifiedGroupId = group
            .group_id()
            .try_into()
            .map_err(OutboundServiceError::fatal)?;
        let api_client = api_clients
            .get(qgid.owning_domain())
            .map_err(OutboundServiceError::fatal)?;

        match commit {
            ResyncCommit::T(commit) => {
                api_client
                    .ds_resync(
                        commit.commit,
                        commit.group_info,
                        &signer,
                        group.group_state_ear_key(),
                        original_leaf_index,
                    )
                    .await?
            }
            ResyncCommit::PQ(bundle) => {
                api_client
                    .ds_apq_resync(
                        *bundle,
                        &signer,
                        group.group_state_ear_key(),
                        original_leaf_index,
                    )
                    .await?
            }
        };

        Ok(())
    }
}

/// A self-group leaf without a signed self-group credential has blocked a
/// resync of the self group.
#[derive(Debug, thiserror::Error)]
#[error("self-group leaf of client {client_id} has no signed credential")]
struct UnsignedSelfGroupLeaf {
    client_id: Uuid,
}

/// Requires every leaf of a served self-group tree, except the one with `own_signature_key`, to
/// carry a signed self-group credential that verifies for the leaf's signature key and
/// `own_user`.
///
/// Fails with [`UnsignedSelfGroupLeaf`] for the first unsigned leaf, and with another error for an
/// invalid credential or a leaf without a self-group credential.
fn ensure_served_self_group_leaves_signed<'a>(
    leaves: impl Iterator<Item = (&'a Credential, &'a [u8])>,
    own_signature_key: &[u8],
    own_user: &UserCredential,
) -> Result<()> {
    for (credential, signature_key) in leaves {
        if signature_key == own_signature_key {
            continue;
        }
        let LeafCredential::SelfGroup(credential) = LeafCredential::from_credential(credential)?
        else {
            bail!("user credential in the self group");
        };
        if !credential.is_signed() {
            return Err(UnsignedSelfGroupLeaf {
                client_id: credential.client_id(),
            }
            .into());
        }
        credential
            .verify(signature_key, own_user.user_id(), own_user.verifying_key())
            .context("invalid self-group credential in the served tree")?;
    }
    Ok(())
}

/// The signature key of each self-group leaf, by client ID.
fn self_group_leaf_keys(group: &Group) -> Result<HashMap<Uuid, Vec<u8>>> {
    let mut keys = HashMap::new();
    for member in group.mls_group().members() {
        let LeafCredential::SelfGroup(credential) =
            LeafCredential::from_credential(&member.credential)?
        else {
            bail!("user credential in the self group");
        };
        keys.insert(credential.client_id(), member.signature_key);
    }
    Ok(keys)
}

/// Require every client in both trees to keep its signature key.
fn ensure_self_group_keys_kept(
    before: &HashMap<Uuid, Vec<u8>>,
    after: &HashMap<Uuid, Vec<u8>>,
) -> Result<()> {
    for (client_id, key_before) in before {
        if let Some(key_after) = after.get(client_id) {
            ensure!(
                key_after == key_before,
                "self-group signature key of client {client_id} changed in resync"
            );
        }
    }
    Ok(())
}

#[derive(Debug, Default)]
struct MembersDiff {
    added: HashSet<UserId>,
    removed: HashSet<UserId>,
}

impl MembersDiff {
    fn compute(mut before: HashSet<UserId>, mut after: HashSet<UserId>) -> Self {
        let intersection: HashSet<_> = before.intersection(&after).cloned().collect();
        before.retain(|user_id| !intersection.contains(user_id));
        after.retain(|user_id| !intersection.contains(user_id));
        Self {
            added: after,
            removed: before,
        }
    }
}

mod persistence {
    use aircommon::codec::{BlobDecoded, BlobEncoded};
    use sqlx::{
        Database, Decode, Encode, Sqlite, Type, encode::IsNull, error::BoxDynError, query,
        query_as, query_scalar,
    };
    use uuid::Uuid;

    use crate::{
        ChatId,
        db::access::{ReadConnection, WriteConnection, WriteDbTransaction},
        utils::persistence::{GroupIdRefWrapper, GroupIdWrapper},
    };

    use super::*;

    macro_rules! sqlx_text_enum {
        ($ty:ty) => {
            impl Type<Sqlite> for $ty {
                fn type_info() -> <Sqlite as Database>::TypeInfo {
                    <String as Type<Sqlite>>::type_info()
                }
            }

            impl Encode<'_, Sqlite> for $ty {
                fn encode_by_ref(
                    &self,
                    buf: &mut <Sqlite as Database>::ArgumentBuffer,
                ) -> Result<IsNull, BoxDynError> {
                    Encode::<Sqlite>::encode(self.as_str(), buf)
                }
            }

            impl Decode<'_, Sqlite> for $ty {
                fn decode(value: <Sqlite as Database>::ValueRef<'_>) -> Result<Self, BoxDynError> {
                    let s: &str = Decode::<Sqlite>::decode(value)?;
                    Ok(Self::from_str(s)?)
                }
            }
        };
    }

    sqlx_text_enum!(ResyncReason);
    sqlx_text_enum!(ResyncStatus);

    impl Resync {
        /// Queues this resync unless the group already has a queue entry.
        pub(crate) async fn enqueue(
            &self,
            mut connection: impl WriteConnection,
        ) -> sqlx::Result<()> {
            debug!(
                ?self.group_id,
                ?self.chat_id,
                %self.reason,
                "Enqueueing resync"
            );

            let group_id = GroupIdRefWrapper::from(&self.group_id);
            let pq_group_id = self.pq_group_id.as_ref().map(GroupIdRefWrapper::from);
            let original_leaf_index = self.original_leaf_index.u32() as i32;
            let connection_contact = self.connection_contact.as_ref().map(BlobEncoded);
            let outgoing_request = self.outgoing_request.as_ref().map(BlobEncoded);
            let accepted_friendship_package =
                self.accepted_friendship_package.as_ref().map(BlobEncoded);
            query!(
                "INSERT INTO resync_queue (
                    group_id,
                    pq_group_id,
                    chat_id,
                    group_state_ear_key,
                    identity_link_wrapper_key,
                    original_leaf_index,
                    shares_vc_leaf,
                    connection_contact,
                    outgoing_request,
                    accepted_friendship_package,
                    status,
                    reason,
                    attempts
                )
                VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, 0)
                ON CONFLICT DO NOTHING",
                group_id,
                pq_group_id,
                self.chat_id,
                self.group_state_ear_key,
                self.identity_link_wrapper_key,
                original_leaf_index,
                self.shares_vc_leaf,
                connection_contact,
                outgoing_request,
                accepted_friendship_package,
                ResyncStatus::Pending as _,
                self.reason as _,
            )
            .execute(connection.as_mut())
            .await?;
            Ok(())
        }

        /// Like [`Resync::enqueue`], but resets an existing entry.
        pub(crate) async fn enqueue_or_reset(
            &self,
            mut connection: impl WriteConnection,
        ) -> sqlx::Result<()> {
            debug!(
                ?self.group_id,
                ?self.chat_id,
                %self.reason,
                "Enqueueing resync, resetting any existing entry"
            );

            let group_id = GroupIdRefWrapper::from(&self.group_id);
            let pq_group_id = self.pq_group_id.as_ref().map(GroupIdRefWrapper::from);
            let original_leaf_index = self.original_leaf_index.u32() as i32;
            let connection_contact = self.connection_contact.as_ref().map(BlobEncoded);
            let outgoing_request = self.outgoing_request.as_ref().map(BlobEncoded);
            let accepted_friendship_package =
                self.accepted_friendship_package.as_ref().map(BlobEncoded);
            query!(
                "INSERT INTO resync_queue (
                    group_id,
                    pq_group_id,
                    chat_id,
                    group_state_ear_key,
                    identity_link_wrapper_key,
                    original_leaf_index,
                    shares_vc_leaf,
                    connection_contact,
                    outgoing_request,
                    accepted_friendship_package,
                    status,
                    reason,
                    attempts
                )
                VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, 0)
                ON CONFLICT (group_id) DO UPDATE SET
                    pq_group_id = excluded.pq_group_id,
                    chat_id = excluded.chat_id,
                    group_state_ear_key = excluded.group_state_ear_key,
                    identity_link_wrapper_key = excluded.identity_link_wrapper_key,
                    original_leaf_index = excluded.original_leaf_index,
                    shares_vc_leaf = excluded.shares_vc_leaf,
                    connection_contact = excluded.connection_contact,
                    outgoing_request = excluded.outgoing_request,
                    accepted_friendship_package = excluded.accepted_friendship_package,
                    status = excluded.status,
                    attempts = 0,
                    not_before = NULL,
                    last_error = NULL,
                    reason = excluded.reason,
                    locked_by = NULL",
                group_id,
                pq_group_id,
                self.chat_id,
                self.group_state_ear_key,
                self.identity_link_wrapper_key,
                original_leaf_index,
                self.shares_vc_leaf,
                connection_contact,
                outgoing_request,
                accepted_friendship_package,
                ResyncStatus::Pending as _,
                self.reason as _,
            )
            .execute(connection.as_mut())
            .await?;
            Ok(())
        }

        /// The state of the queue entry of the given group, if there is one.
        pub(crate) async fn status(
            mut connection: impl ReadConnection,
            group_id: &GroupId,
        ) -> sqlx::Result<Option<ResyncStatus>> {
            let group_id = group_id.as_slice();
            query_scalar!(
                r#"SELECT status AS "status: ResyncStatus"
                FROM resync_queue
                WHERE group_id = ?"#,
                group_id
            )
            .fetch_optional(connection.as_mut())
            .await
        }

        /// Whether the group has a queue entry that was given up on.
        pub(crate) async fn is_failed(
            connection: impl ReadConnection,
            group_id: &GroupId,
        ) -> sqlx::Result<bool> {
            Ok(Self::status(connection, group_id).await? == Some(ResyncStatus::Failed))
        }

        /// The queue entry of the given group, rendered for the debug screen.
        pub(crate) async fn debug_info(
            mut connection: impl ReadConnection,
            group_id: &GroupId,
        ) -> sqlx::Result<Option<ResyncDebugInfo>> {
            struct DebugRecord {
                status: ResyncStatus,
                reason: ResyncReason,
                attempts: i64,
                not_before: Option<DateTime<Utc>>,
                last_error: Option<String>,
            }

            let group_id = group_id.as_slice();
            let record = query_as!(
                DebugRecord,
                r#"SELECT
                    status AS "status: _",
                    reason AS "reason: _",
                    attempts,
                    not_before AS "not_before: _",
                    last_error
                FROM resync_queue
                WHERE group_id = ?"#,
                group_id
            )
            .fetch_optional(connection.as_mut())
            .await?;

            Ok(record.map(|record| ResyncDebugInfo {
                status: record.status.to_string(),
                reason: record.reason.to_string(),
                attempts: record.attempts as u32,
                not_before: record.not_before.map(|dt| dt.to_rfc3339()),
                last_error: record.last_error,
            }))
        }

        /// Dequeue a due resync operation for processing that has not been
        /// locked by this task.
        pub(crate) async fn dequeue(
            txn: &mut WriteDbTransaction<'_>,
            task_id: Uuid,
            now: DateTime<Utc>,
        ) -> anyhow::Result<Option<Resync>> {
            struct ResyncRecord {
                chat_id: Option<ChatId>,
                group_id: GroupIdWrapper,
                pq_group_id: Option<GroupIdWrapper>,
                group_state_ear_key: GroupStateEarKey,
                identity_link_wrapper_key: IdentityLinkWrapperKey,
                original_leaf_index: i32,
                shares_vc_leaf: bool,
                connection_contact: Option<BlobDecoded<ConnectionContact>>,
                outgoing_request: Option<BlobDecoded<OutgoingRequest>>,
                accepted_friendship_package: Option<BlobDecoded<EncryptedFriendshipPackage>>,
                reason: ResyncReason,
                attempts: i64,
            }

            let Some(group_id) = query_scalar!(
                r#"
                SELECT group_id
                FROM resync_queue
                WHERE (locked_by IS NULL OR locked_by != ?1)
                    AND status = ?2
                    AND (not_before IS NULL OR not_before <= ?3)
                LIMIT 1
                "#,
                task_id,
                ResyncStatus::Pending as _,
                now,
            )
            .fetch_optional(txn.as_mut())
            .await?
            else {
                return Ok(None);
            };

            let resync = query_as!(
                ResyncRecord,
                r#"UPDATE resync_queue
                    SET locked_by = ?2
                    WHERE group_id = ?1
                RETURNING
                    chat_id AS "chat_id: _",
                    group_id AS "group_id: _",
                    pq_group_id AS "pq_group_id: _",
                    group_state_ear_key AS "group_state_ear_key: _",
                    identity_link_wrapper_key AS "identity_link_wrapper_key: _",
                    original_leaf_index AS "original_leaf_index: _",
                    shares_vc_leaf AS "shares_vc_leaf: _",
                    connection_contact AS "connection_contact: _",
                    outgoing_request AS "outgoing_request: _",
                    accepted_friendship_package AS "accepted_friendship_package: _",
                    reason AS "reason: _",
                    attempts
                "#,
                group_id,
                task_id,
            )
            .fetch_optional(txn.as_mut())
            .await?
            .map(|record| Resync {
                chat_id: record.chat_id,
                group_id: record.group_id.0,
                pq_group_id: record.pq_group_id.map(|id| id.0),
                group_state_ear_key: record.group_state_ear_key,
                identity_link_wrapper_key: record.identity_link_wrapper_key,
                original_leaf_index: LeafNodeIndex::new(record.original_leaf_index as u32),
                shares_vc_leaf: record.shares_vc_leaf,
                connection_contact: record.connection_contact.map(BlobDecoded::into_inner),
                outgoing_request: record.outgoing_request.map(BlobDecoded::into_inner),
                accepted_friendship_package: record
                    .accepted_friendship_package
                    .map(BlobDecoded::into_inner),
                reason: record.reason,
                attempts: record.attempts as u32,
            });

            Ok(resync)
        }

        pub(crate) async fn status_for_chat(
            mut connection: impl ReadConnection,
            chat_id: &ChatId,
        ) -> sqlx::Result<Option<ResyncStatus>> {
            // An onboarding entry has no chat id yet, so also match on the chat's group.
            query_scalar!(
                r#"SELECT status AS "status: _"
                FROM resync_queue
                WHERE chat_id = ?1
                    OR group_id = (SELECT group_id FROM chat WHERE chat_id = ?1)"#,
                chat_id,
            )
            .fetch_optional(connection.as_mut())
            .await
        }

        /// Whether the group has a queue entry that onboards into the connection
        /// group of an outgoing request.
        pub(crate) async fn onboards_outgoing_request(
            mut connection: impl ReadConnection,
            group_id: &GroupId,
        ) -> sqlx::Result<bool> {
            let group_id = group_id.as_slice();
            query_scalar!(
                r#"SELECT EXISTS (
                    SELECT 1 FROM resync_queue
                    WHERE group_id = ? AND outgoing_request IS NOT NULL
                ) AS "onboards: bool""#,
                group_id,
            )
            .fetch_one(connection.as_mut())
            .await
        }

        /// Records that the recipient accepted the outgoing request the group's
        /// queue entry onboards into.
        pub(crate) async fn record_acceptance(
            mut connection: impl WriteConnection,
            group_id: &GroupId,
            friendship_package: &EncryptedFriendshipPackage,
        ) -> sqlx::Result<()> {
            let group_id = group_id.as_slice();
            let friendship_package = BlobEncoded(friendship_package);
            query!(
                "UPDATE resync_queue
                SET accepted_friendship_package = ?2
                WHERE group_id = ?1",
                group_id,
                friendship_package,
            )
            .execute(connection.as_mut())
            .await?;
            Ok(())
        }

        /// Records the mute of the chat the group's onboarding creates. Does
        /// nothing if the group has no queue entry.
        pub(crate) async fn record_mute(
            mut connection: impl WriteConnection,
            group_id: &GroupId,
            muted_until: Option<ChatMuted>,
        ) -> sqlx::Result<()> {
            let group_id = group_id.as_slice();
            let muted_until = muted_until.map(ChatMuted::into_date_time);
            query!(
                "UPDATE resync_queue
                SET muted_until = ?2
                WHERE group_id = ?1",
                group_id,
                muted_until,
            )
            .execute(connection.as_mut())
            .await?;
            Ok(())
        }

        /// The mute [`Self::record_mute`] recorded for the group.
        pub(crate) async fn recorded_mute(
            mut connection: impl ReadConnection,
            group_id: &GroupId,
        ) -> sqlx::Result<Option<ChatMuted>> {
            let group_id = group_id.as_slice();
            let muted_until: Option<Option<DateTime<Utc>>> = query_scalar!(
                r#"SELECT muted_until AS "muted_until: _"
                FROM resync_queue
                WHERE group_id = ?"#,
                group_id,
            )
            .fetch_optional(connection.as_mut())
            .await?;
            Ok(muted_until.flatten().map(ChatMuted::from))
        }

        /// Records a spent attempt and when the next one may run.
        pub(crate) async fn record_failed_attempt(
            mut connection: impl WriteConnection,
            group_id: &GroupId,
            attempts: u32,
            not_before: DateTime<Utc>,
            last_error: &str,
        ) -> sqlx::Result<()> {
            let group_id = group_id.as_slice();
            let attempts = attempts as i64;
            query!(
                "UPDATE resync_queue
                SET attempts = ?2, not_before = ?3, last_error = ?4
                WHERE group_id = ?1",
                group_id,
                attempts,
                not_before,
                last_error,
            )
            .execute(connection.as_mut())
            .await?;
            Ok(())
        }

        /// Gives up on the entry, keeping it for inspection.
        pub(crate) async fn mark_failed(
            mut connection: impl WriteConnection,
            group_id: &GroupId,
            last_error: &str,
        ) -> sqlx::Result<()> {
            let group_id_bytes = group_id.as_slice();
            query!(
                "UPDATE resync_queue
                SET status = ?2, not_before = NULL, last_error = ?3
                WHERE group_id = ?1",
                group_id_bytes,
                ResyncStatus::Failed as _,
                last_error,
            )
            .execute(connection.as_mut())
            .await?;
            Ok(())
        }

        pub(crate) async fn remove(
            mut connection: impl WriteConnection,
            group_id: &GroupId,
        ) -> sqlx::Result<()> {
            let group_id_bytes = group_id.as_slice();
            query!(
                "DELETE FROM resync_queue WHERE group_id = ?",
                group_id_bytes
            )
            .execute(connection.as_mut())
            .await?;
            Ok(())
        }
    }
}

enum ResyncCommit {
    T(Box<ResyncTCommit>),
    PQ(Box<ApqCommitMessageBundle>),
}

struct ResyncTCommit {
    commit: MlsMessageOut,
    group_info: MlsMessageOut,
}

#[cfg(test)]
mod tests {
    use std::assert_matches;

    use aircommon::{
        credentials::{
            SelfGroupCredential, keys::UserSigningKey, test_utils::random_user_signing_key,
        },
        crypto::aead::keys::FriendshipPackageEarKey,
    };
    use airprotos::client::component::{GroupTombstone, TombstoneContext};
    use chrono::{TimeDelta, TimeZone};

    use crate::{
        ChatAttributes, EventMessage, Message,
        db::access::DbAccess,
        job::pending_chat_operation::{
            PendingChatOperation, tests::setup_group_with_pending_operation,
        },
        utils::persistence::open_db_in_memory,
    };

    use super::*;

    #[test]
    fn self_group_resync_keeps_known_keys() {
        let kept = Uuid::new_v4();
        let unlinked = Uuid::new_v4();
        let linked = Uuid::new_v4();
        let before = HashMap::from([(kept, vec![1]), (unlinked, vec![2])]);
        let after = HashMap::from([(kept, vec![1]), (linked, vec![3])]);
        ensure_self_group_keys_kept(&before, &after).unwrap();
    }

    #[test]
    fn self_group_resync_rejects_a_changed_key() {
        let client_id = Uuid::new_v4();
        let before = HashMap::from([(client_id, vec![1])]);
        let after = HashMap::from([(client_id, vec![2])]);
        let error = ensure_self_group_keys_kept(&before, &after).unwrap_err();
        assert!(
            error.to_string().contains("changed in resync"),
            "unexpected error: {error:#}"
        );
    }

    fn signed_self_group_credential(signature_key: &[u8], user: &UserSigningKey) -> Credential {
        SelfGroupCredential::signed(Uuid::new_v4(), signature_key, user)
            .unwrap()
            .to_credential()
            .unwrap()
    }

    #[test]
    fn self_group_resync_accepts_signed_leaves_and_skips_its_own() {
        let user = random_user_signing_key();
        let own_key = [0; 32];
        let leaves = [
            (
                SelfGroupCredential::new(Uuid::new_v4())
                    .to_credential()
                    .unwrap(),
                own_key,
            ),
            (signed_self_group_credential(&[1; 32], &user), [1; 32]),
        ];
        ensure_served_self_group_leaves_signed(
            leaves
                .iter()
                .map(|(credential, key)| (credential, key.as_slice())),
            &own_key,
            user.credential(),
        )
        .unwrap();
    }

    #[test]
    fn self_group_resync_waits_for_an_unsigned_leaf() {
        let user = random_user_signing_key();
        let client_id = Uuid::new_v4();
        let leaves = [
            (signed_self_group_credential(&[1; 32], &user), [1; 32]),
            (
                SelfGroupCredential::new(client_id).to_credential().unwrap(),
                [2; 32],
            ),
        ];
        let error = ensure_served_self_group_leaves_signed(
            leaves
                .iter()
                .map(|(credential, key)| (credential, key.as_slice())),
            &[0; 32],
            user.credential(),
        )
        .unwrap_err();
        let error = error
            .downcast_ref::<UnsignedSelfGroupLeaf>()
            .expect("unexpected error");
        assert_eq!(error.client_id, client_id);
    }

    #[test]
    fn self_group_resync_rejects_a_leaf_signed_by_another_user() {
        let user = random_user_signing_key();
        let other = random_user_signing_key();
        let leaves = [(signed_self_group_credential(&[1; 32], &other), [1; 32])];
        let error = ensure_served_self_group_leaves_signed(
            leaves
                .iter()
                .map(|(credential, key)| (credential, key.as_slice())),
            &[0; 32],
            user.credential(),
        )
        .unwrap_err();
        assert!(!error.is::<UnsignedSelfGroupLeaf>(), "{error:#}");
        assert!(
            error.to_string().contains("invalid self-group credential"),
            "unexpected error: {error:#}"
        );
    }

    /// A chat and a matching queue entry. The queue only stores ids and keys,
    /// so no MLS group is needed.
    async fn setup(reason: ResyncReason) -> anyhow::Result<(DbAccess, Resync)> {
        let pool = DbAccess::for_tests(open_db_in_memory().await?);

        let qgid = QualifiedGroupId::new(Uuid::new_v4(), "example.com".parse()?);
        let group_id = GroupId::from(qgid);
        let chat = Chat::new_group_chat(
            group_id.clone(),
            ChatAttributes::new("Test chat".into(), None),
        );
        let chat_id = chat.id();
        chat.store(pool.write().await?).await?;

        let resync = Resync {
            chat_id: Some(chat_id),
            group_id,
            pq_group_id: None,
            group_state_ear_key: GroupStateEarKey::random()?,
            identity_link_wrapper_key: IdentityLinkWrapperKey::random()?,
            original_leaf_index: LeafNodeIndex::new(0),
            shares_vc_leaf: false,
            connection_contact: None,
            outgoing_request: None,
            accepted_friendship_package: None,
            reason,
            attempts: 0,
        };

        Ok((pool, resync))
    }

    /// A group with a chat, a pending chat operation and a queued resync, as a
    /// resync that finds the group deleted sees it. Returns the group's owner.
    async fn setup_deleted_group() -> anyhow::Result<(DbAccess, GroupId, ChatId, UserId)> {
        let (pool, chat_id) = Box::pin(setup_group_with_pending_operation()).await?;
        let group = Group::load_with_chat_id(pool.read().await?, chat_id)
            .await?
            .context("group not found")?;
        Resync::for_group(chat_id, &group, ResyncReason::Manual)
            .enqueue(pool.write().await?)
            .await?;
        assert!(
            PendingChatOperation::load(pool.read().await?, &chat_id)
                .await?
                .is_some()
        );
        Ok((
            pool,
            group.group_id().clone(),
            chat_id,
            group.own_user_id().clone(),
        ))
    }

    async fn load_chat(pool: &DbAccess, chat_id: ChatId) -> anyhow::Result<Chat> {
        pool.with_read_transaction(async |txn| Chat::load(txn, &chat_id).await)
            .await?
            .context("chat not found")
    }

    fn group_deleted() -> GroupClosed {
        GroupClosed {
            closer: UserId::random("example.com".parse().unwrap()),
            tombstone: GroupTombstone::deleted(
                Utc.with_ymd_and_hms(2026, 10, 13, 12, 0, 0).unwrap().into(),
            ),
        }
    }

    async fn deletion_message_times(
        pool: &DbAccess,
        chat_id: ChatId,
        deleter: &UserId,
    ) -> anyhow::Result<Vec<DateTime<Utc>>> {
        let messages = ChatMessage::load_multiple(pool.read().await?, chat_id, 100).await?;
        let deletion = Message::Event(EventMessage::System(SystemMessage::DeleteGroup(
            deleter.clone(),
        )));
        Ok(messages
            .iter()
            .filter(|message| message.message() == &deletion)
            .map(|message| message.timestamp())
            .collect())
    }

    async fn assert_group_torn_down(
        pool: &DbAccess,
        group_id: &GroupId,
        chat_id: ChatId,
    ) -> anyhow::Result<()> {
        assert!(Group::load(pool.read().await?, group_id).await?.is_none());
        assert!(
            PendingChatOperation::load(pool.read().await?, &chat_id)
                .await?
                .is_none()
        );
        assert!(
            Resync::status(pool.read().await?, group_id)
                .await?
                .is_none()
        );
        Ok(())
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_deleted_group_ends_the_chat_with_its_members() -> anyhow::Result<()> {
        let (pool, group_id, chat_id, owner) = setup_deleted_group().await?;
        let deleted = group_deleted();

        pool.write()
            .await?
            .with_transaction(async |txn| handle_group_closed(txn, &group_id, &deleted).await)
            .await?;

        let chat = load_chat(&pool, chat_id).await?;
        assert_eq!(chat.status(), &ChatStatus::inactive(vec![owner]));
        assert_eq!(
            deletion_message_times(&pool, chat_id, &deleted.closer).await?,
            [*deleted.tombstone.timestamp.unwrap().as_ref()]
        );
        assert_group_torn_down(&pool, &group_id, chat_id).await?;

        Ok(())
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn an_unknown_tombstone_without_timestamp_announces_the_deletion_now()
    -> anyhow::Result<()> {
        let (pool, group_id, chat_id, owner) = setup_deleted_group().await?;
        let closed = GroupClosed {
            closer: UserId::random("example.com".parse().unwrap()),
            tombstone: GroupTombstone {
                timestamp: None,
                context: TombstoneContext::Unknown,
            },
        };

        let before = Utc::now();
        pool.write()
            .await?
            .with_transaction(async |txn| handle_group_closed(txn, &group_id, &closed).await)
            .await?;
        let after = Utc::now();

        let chat = load_chat(&pool, chat_id).await?;
        assert_eq!(chat.status(), &ChatStatus::inactive(vec![owner]));
        let [time] = deletion_message_times(&pool, chat_id, &closed.closer).await?[..] else {
            panic!("expected one deletion message");
        };
        assert!(before <= time && time <= after);
        assert_group_torn_down(&pool, &group_id, chat_id).await?;

        Ok(())
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_deleted_group_adds_no_message_to_an_inactive_chat() -> anyhow::Result<()> {
        let (pool, group_id, chat_id, _owner) = setup_deleted_group().await?;
        let deleted = group_deleted();
        let inactive = ChatStatus::inactive(Vec::new());
        pool.write()
            .await?
            .with_transaction(async |txn| Chat::update_status(txn, chat_id, &inactive).await)
            .await?;

        pool.write()
            .await?
            .with_transaction(async |txn| handle_group_closed(txn, &group_id, &deleted).await)
            .await?;

        let chat = load_chat(&pool, chat_id).await?;
        assert_eq!(chat.status(), &inactive);
        assert!(
            deletion_message_times(&pool, chat_id, &deleted.closer)
                .await?
                .is_empty()
        );
        assert_group_torn_down(&pool, &group_id, chat_id).await?;

        Ok(())
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_deleted_group_without_a_chat_creates_none() -> anyhow::Result<()> {
        let (pool, group_id, chat_id, _owner) = setup_deleted_group().await?;
        let deleted = group_deleted();
        Chat::delete(pool.write().await?, chat_id).await?;
        let group = Group::load(pool.read().await?, &group_id)
            .await?
            .context("group deleted with the chat")?;
        let mut resync = Resync::for_group(chat_id, &group, ResyncReason::Onboarding);
        resync.chat_id = None;
        resync.enqueue(pool.write().await?).await?;
        assert!(
            Resync::status(pool.read().await?, &group_id)
                .await?
                .is_some()
        );
        let chats_before = Chat::load_ordered_ids(pool.read().await?).await?;

        pool.write()
            .await?
            .with_transaction(async |txn| handle_group_closed(txn, &group_id, &deleted).await)
            .await?;

        assert_eq!(
            Chat::load_ordered_ids(pool.read().await?).await?,
            chats_before
        );
        assert!(Group::load(pool.read().await?, &group_id).await?.is_none());
        assert!(
            Resync::status(pool.read().await?, &group_id)
                .await?
                .is_none()
        );

        Ok(())
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn enqueue_is_idempotent() -> anyhow::Result<()> {
        let (pool, resync) = setup(ResyncReason::FutureEpoch).await?;
        let group_id = resync.group_id.clone();
        let mut connection = pool.write().await?;

        resync.enqueue(&mut connection).await?;
        Resync::record_failed_attempt(
            &mut connection,
            &group_id,
            3,
            Utc::now() - TimeDelta::seconds(1),
            "boom",
        )
        .await?;

        // A second enqueue must not reset the reason or the spent attempts.
        let mut again = resync;
        again.reason = ResyncReason::Manual;
        again.enqueue(&mut connection).await?;

        let dequeued = connection
            .with_transaction(async |txn| Resync::dequeue(txn, Uuid::new_v4(), Utc::now()).await)
            .await?
            .expect("entry should be due");
        assert_eq!(dequeued.reason, ResyncReason::FutureEpoch);
        assert_eq!(dequeued.attempts, 3);

        Ok(())
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn onboarding_keeps_the_outgoing_request_and_its_acceptance() -> anyhow::Result<()> {
        let (pool, mut resync) = setup(ResyncReason::Onboarding).await?;
        let group_id = resync.group_id.clone();
        let request = OutgoingRequest::Targeted {
            user_id: UserId::random("example.com".parse()?),
            friendship_package_ear_key: FriendshipPackageEarKey::random()?,
            origin_group_id: Some(GroupId::from(QualifiedGroupId::new(
                Uuid::new_v4(),
                "example.com".parse()?,
            ))),
            sent_at: Some(TimeStamp::now()),
        };
        resync.chat_id = None;
        resync.outgoing_request = Some(request.clone());
        let mut connection = pool.write().await?;
        resync.enqueue(&mut connection).await?;
        assert!(Resync::onboards_outgoing_request(&mut connection, &group_id).await?);

        let friendship_package = EncryptedFriendshipPackage::random();
        Resync::record_acceptance(&mut connection, &group_id, &friendship_package).await?;

        let dequeued = connection
            .with_transaction(async |txn| Resync::dequeue(txn, Uuid::new_v4(), Utc::now()).await)
            .await?
            .expect("entry should be due");
        assert_eq!(dequeued.outgoing_request, Some(request));
        let accepted = dequeued
            .accepted_friendship_package
            .expect("the acceptance should be kept");
        assert_eq!(
            accepted.aead_ciphertext(),
            friendship_package.aead_ciphertext()
        );

        Ok(())
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn only_onboarding_into_an_outgoing_request_takes_a_join() -> anyhow::Result<()> {
        let (pool, resync) = setup(ResyncReason::Onboarding).await?;
        let group_id = resync.group_id.clone();
        let mut connection = pool.write().await?;
        resync.enqueue(&mut connection).await?;
        assert!(!Resync::onboards_outgoing_request(&mut connection, &group_id).await?);

        let unknown = GroupId::from(QualifiedGroupId::new(
            Uuid::new_v4(),
            "example.com".parse()?,
        ));
        assert!(!Resync::onboards_outgoing_request(&mut connection, &unknown).await?);

        Ok(())
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn failed_entry_is_inert() -> anyhow::Result<()> {
        let (pool, resync) = setup(ResyncReason::FutureEpoch).await?;
        let group_id = resync.group_id.clone();
        let chat_id = resync.chat_id.expect("chat id");
        let mut connection = pool.write().await?;

        resync.enqueue(&mut connection).await?;
        Resync::mark_failed(&mut connection, &group_id, "boom").await?;

        assert_eq!(
            Resync::status(&mut connection, &group_id).await?,
            Some(ResyncStatus::Failed)
        );

        // Re-scheduling the same group is a no-op while the entry is failed.
        let mut again = resync;
        again.reason = ResyncReason::Manual;
        again.enqueue(&mut connection).await?;
        assert_matches!(
            Resync::status(&mut connection, &group_id).await?,
            Some(ResyncStatus::Failed)
        );

        assert_matches!(
            Resync::status_for_chat(&mut connection, &chat_id).await?,
            Some(ResyncStatus::Failed)
        );
        assert!(
            connection
                .with_transaction(async |txn| Resync::dequeue(txn, Uuid::new_v4(), Utc::now()).await)
                .await?
                .is_none()
        );

        Ok(())
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn enqueue_or_reset_revives_failed_entry() -> anyhow::Result<()> {
        let (pool, resync) = setup(ResyncReason::FutureEpoch).await?;
        let group_id = resync.group_id.clone();
        let mut connection = pool.write().await?;

        resync.enqueue(&mut connection).await?;
        Resync::record_failed_attempt(
            &mut connection,
            &group_id,
            4,
            Utc::now() + TimeDelta::hours(1),
            "boom",
        )
        .await?;
        Resync::mark_failed(&mut connection, &group_id, "boom").await?;

        let mut manual = resync;
        manual.reason = ResyncReason::Manual;
        manual.enqueue_or_reset(&mut connection).await?;

        assert_eq!(
            Resync::status(&mut connection, &group_id).await?,
            Some(ResyncStatus::Pending)
        );
        let dequeued = connection
            .with_transaction(async |txn| Resync::dequeue(txn, Uuid::new_v4(), Utc::now()).await)
            .await?
            .expect("entry should be due again");
        assert_eq!(dequeued.reason, ResyncReason::Manual);
        assert_eq!(dequeued.attempts, 0);

        Ok(())
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn backoff_defers_the_next_attempt() -> anyhow::Result<()> {
        let (pool, resync) = setup(ResyncReason::FutureEpoch).await?;
        let group_id = resync.group_id.clone();
        let mut connection = pool.write().await?;

        resync.enqueue(&mut connection).await?;

        let now = Utc::now();
        let not_before = now + TimeDelta::minutes(5);
        Resync::record_failed_attempt(&mut connection, &group_id, 1, not_before, "boom").await?;

        assert!(
            connection
                .with_transaction(async |txn| Resync::dequeue(txn, Uuid::new_v4(), now).await)
                .await?
                .is_none()
        );

        let later = not_before + TimeDelta::seconds(1);
        let dequeued = connection
            .with_transaction(async |txn| Resync::dequeue(txn, Uuid::new_v4(), later).await)
            .await?
            .expect("entry should be due");
        assert_eq!(dequeued.attempts, 1);

        Ok(())
    }
}
