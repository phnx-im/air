// SPDX-FileCopyrightText: 2023 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

use aircommon::{credentials::LeafCredential, identifiers::QsReference, utils::removed_clients};
use airprotos::client::app_data::ClientAppData;
use mimi_room_policy::RoleIndex;
use mls_assist::{
    group::{
        ProcessedAssistedMessage,
        apq::{ApqGroupRef, ApqRetainedWelcomeInfo},
    },
    messages::SerializedMlsMessage,
    openmls::prelude::Sender,
    provider_traits::MlsAssistProvider,
};
use mls_assist::{
    messages::{ApqAssistedMessageIn, AssistedMessageIn},
    openmls::prelude::{LeafNode, LeafNodeIndex, ProcessedMessageContent},
};
use tracing::error;

use crate::errors::ResyncClientError;

use super::{
    apq::ApqExternalCommit,
    client_references::ClientReferencesSnapshot,
    group_state::{DsGroupState, leaf_credential_is_valid},
    user_credentials::{EnteringCredentials, Unauthenticated},
};

/// Outcome of a resync: the message to distribute, plus the queue of the leaf the
/// resync replaced when that leaf is being taken over by a sibling emulator
/// client.
pub(crate) struct ResyncOutcome {
    pub(crate) message: SerializedMlsMessage,
    pub(crate) sibling_queue: Option<QsReference>,
}

impl DsGroupState {
    /// Change the room-state role of every removed client to `Outsider`, using `sender` as the
    /// acting party.
    fn change_removed_roles_to_outsider(
        &mut self,
        sender: &LeafCredential,
        removed_indices: &[LeafNodeIndex],
    ) -> Result<(), ResyncClientError> {
        let sender_identity = sender.room_policy_identity();
        for &removed_index in removed_indices {
            let removed = self
                .leaf_credential(removed_index)
                .ok_or(ResyncClientError::InvalidMessage)?;
            let removed_identity = removed.room_policy_identity();
            self.room_state_change_role(&sender_identity, &removed_identity, RoleIndex::Outsider)
                .ok_or_else(|| {
                    error!(%removed_index, "Failed to change role of removed client");
                    ResyncClientError::InvalidMessage
                })?;
        }
        Ok(())
    }

    /// Rejects a resync whose new leaf belongs to another owner than the leaf it replaces.
    fn ensure_same_owner(
        new: &LeafCredential,
        replaced: &LeafCredential,
    ) -> Result<(), ResyncClientError> {
        if new.room_policy_identity() != replaced.room_policy_identity() {
            error!("Resync leaf changes the owner of the sender's leaf");
            return Err(ResyncClientError::InvalidMessage);
        }
        Ok(())
    }

    /// Rejects a resync that turns a virtual-client leaf into a regular one.
    fn ensure_vc_leaf_kept(
        &self,
        replaced_index: LeafNodeIndex,
        new_leaf: &LeafNode,
    ) -> Result<(), ResyncClientError> {
        if self.leaf_is_virtual_client(replaced_index)
            && !ClientAppData::leaf_is_virtual_client(new_leaf)
        {
            error!(%replaced_index, "Resync replaces a virtual-client leaf with a regular leaf");
            return Err(ResyncClientError::VcLeafDowngrade);
        }
        Ok(())
    }

    /// Returns the credential of the resyncing client.
    ///
    /// `removed_indices` are the leaves the resync removes, among them the one the new leaf
    /// replaces. This function also ensures that the self-group user remains consistent.
    fn resync_entering_credentials(
        &self,
        new_credential: LeafCredential,
        new_leaf_key: &[u8],
        removed_indices: &[LeafNodeIndex],
    ) -> Result<EnteringCredentials, ResyncClientError> {
        let mut entering_credentials = EnteringCredentials::default();
        entering_credentials
            .push(new_credential, new_leaf_key.to_vec())
            .map_err(|error| {
                error!(%error, "Invalid resync leaf credential");
                ResyncClientError::InvalidMessage
            })?;
        if self.is_self_group()
            && !self.self_group_user_is_consistent(&entering_credentials, removed_indices)
        {
            error!("Self-group credentials contain different user IDs");
            return Err(ResyncClientError::InvalidMessage);
        }
        Ok(entering_credentials)
    }

    /// An external commit re-adds the client at the leftmost blank leaf. If it differs from the
    /// original leaf index, re-key the member profile accordingly, so that fan-out exclusion and QS
    /// references stay correct.
    fn rekey_sender_profile(&mut self, old_index: LeafNodeIndex, new_index: LeafNodeIndex) {
        if new_index != old_index
            && let Some(mut profile) = self.member_profiles.remove(&old_index)
        {
            profile.leaf_index = new_index;
            // The external committer joins at the leftmost blank leaf. At this point all profiles
            // of clients removed by this commit (including the sender's old entry) have been
            // removed, so the new index is guaranteed to be vacant.
            debug_assert!(!self.member_profiles.contains_key(&new_index));
            self.member_profiles.insert(new_index, profile);
        }
    }

    pub(super) fn resync_client(
        &mut self,
        external_commit: AssistedMessageIn,
        sender_index: LeafNodeIndex,
    ) -> Result<Unauthenticated<ResyncOutcome>, ResyncClientError> {
        // Process message (but don't apply it yet). This performs mls-assist-level validations.
        let processed_assisted_message_plus = self
            .group()
            .process_assisted_message(self.provider.crypto(), external_commit)?;

        // Perform DS-level validation
        // Make sure that we have the right message type.
        let processed_message =
            if let ProcessedAssistedMessage::Commit(processed_message, _group_info) =
                &processed_assisted_message_plus.processed_assisted_message
            {
                processed_message
            } else {
                // This should be a commit.
                return Err(ResyncClientError::InvalidMessage);
            };

        let ProcessedMessageContent::StagedCommitMessage(staged_commit_message) =
            processed_message.content()
        else {
            // This should be a staged commit message.
            return Err(ResyncClientError::InvalidMessage);
        };

        if !self.group_flags_unchanged(staged_commit_message) {
            error!("Commit would change the self-group flag or the tombstone");
            return Err(ResyncClientError::InvalidMessage);
        }

        // The external commit info handed the resyncing client the pending
        // self-remove proposals, so its commit has to carry them.
        self.ensure_self_removes_committed(staged_commit_message)?;

        // Check if it's an external commit.
        if !matches!(processed_message.sender(), Sender::NewMemberCommit) {
            return Err(ResyncClientError::InvalidMessage);
        }

        // The resyncing sender rejoins with a fresh leaf. Its credential must match the group kind.
        let new_leaf = staged_commit_message
            .update_path_leaf_node()
            .ok_or(ResyncClientError::InvalidMessage)?;
        let new_credential =
            LeafCredential::from_credential(new_leaf.credential()).map_err(|error| {
                error!(%error, "Resync leaf credential is invalid");
                ResyncClientError::InvalidMessage
            })?;
        if !leaf_credential_is_valid(
            &new_credential,
            new_leaf.signature_key().as_slice(),
            self.is_self_group(),
        ) {
            error!("Resync leaf credential does not match group kind");
            return Err(ResyncClientError::InvalidMessage);
        }

        if !staged_commit_message
            .remove_proposals()
            .any(|p| p.remove_proposal().removed() == sender_index)
        {
            // There must be a remove proposal for the sender.
            //
            // Note: The commit might contain multiple remove proposals.
            return Err(ResyncClientError::InvalidMessage);
        }

        let sender = self
            .leaf_credential(sender_index)
            .ok_or(ResyncClientError::InvalidMessage)?;
        Self::ensure_same_owner(&new_credential, &sender)?;
        self.ensure_vc_leaf_kept(sender_index, new_leaf)?;

        // Collect all removed clients except the sender.
        let mut removed_indices = removed_clients(staged_commit_message);
        let entering_credentials = self.resync_entering_credentials(
            new_credential,
            new_leaf.signature_key().as_slice(),
            &removed_indices,
        )?;
        let sender_index_pos = removed_indices
            .iter()
            .position(|&index| index == sender_index)
            .ok_or_else(|| {
                error!(%sender_index, "Sender not found in removed clients");
                ResyncClientError::InvalidMessage
            })?;
        removed_indices.swap_remove(sender_index_pos);

        // Change room state roles of removed clients to outsider.
        self.change_removed_roles_to_outsider(&sender, &removed_indices)?;

        // If the leaf this commit installs is a virtual-client leaf while the one
        // it replaces is not, the replaced leaf is operated by a sibling emulator
        // client that must follow onto it. Capture its queue before
        // `rekey_sender_profile` moves the profile.
        let sibling_queue = (!self.leaf_is_virtual_client(sender_index)
            && staged_commit_message
                .update_path_leaf_node()
                .is_some_and(ClientAppData::leaf_is_virtual_client))
        .then(|| self.queue_config_at(sender_index))
        .flatten();

        // Everything seems to be okay.
        // Now we have to update the group state and distribute.

        let new_sender_index = self
            .group()
            .ext_commit_sender_index(staged_commit_message)
            .map_err(|error| {
                error!(%error, "Error getting sender index");
                ResyncClientError::InvalidMessage
            })?;

        // We just accept the message into the group state.
        let retained_welcome_info = self.group.accept_processed_message(
            self.provider.storage(),
            processed_assisted_message_plus.processed_assisted_message,
        )?;
        self.warn_about_resurrected_leaves(
            "resync",
            removed_indices.iter().copied().chain([sender_index]),
            new_sender_index,
        );

        self.remove_profiles(removed_indices);

        self.rekey_sender_profile(sender_index, new_sender_index);

        #[cfg(debug_assertions)]
        self.check_member_profiles("resync");

        self.stage_welcome_info(retained_welcome_info);

        Ok(Unauthenticated::new(
            ResyncOutcome {
                message: processed_assisted_message_plus.serialized_mls_message,
                sibling_queue,
            },
            entering_credentials,
        ))
    }

    pub(super) fn apq_resync_client(
        t_group_state: &mut Self,
        pq_group_state: &mut Self,
        external_commit: ApqAssistedMessageIn,
        t_sender_index: LeafNodeIndex,
    ) -> Result<Unauthenticated<ResyncOutcome>, ResyncClientError> {
        let client_references_before = ClientReferencesSnapshot::of(t_group_state);
        let processed_assisted_message_plus =
            ApqGroupRef::from_groups(&mut t_group_state.group, &mut pq_group_state.group)
                .process_apq_assisted_message(
                    t_group_state.provider.crypto(),
                    external_commit,
                    |_, _| true,
                )?;

        let ApqExternalCommit {
            t_staged_commit,
            pq_staged_commit,
            aad: _,
            t_new_leaf,
            pq_new_leaf: _,
            new_credential: t_new_credential,
            new_sender_index: t_new_sender_index,
        } = Self::validate_apq_external_commit(
            t_group_state,
            pq_group_state,
            &processed_assisted_message_plus.processed_assisted_message,
        )?;

        // See the T-only variant. Both legs park their own copy of a
        // self-remove proposal, so both have to see it committed.
        t_group_state.ensure_self_removes_committed(t_staged_commit)?;
        pq_group_state.ensure_self_removes_committed(pq_staged_commit)?;

        // The resyncing sender's fresh T leaf must match the group kind. The PQ leaf is bound to it
        // by the shared signature key.
        if !leaf_credential_is_valid(
            &t_new_credential,
            t_new_leaf.signature_key().as_slice(),
            t_group_state.is_self_group(),
        ) {
            error!("Resync leaf credential does not match group kind");
            return Err(ResyncClientError::InvalidMessage);
        }

        let t_sender = t_group_state
            .leaf_credential(t_sender_index)
            .ok_or(ResyncClientError::InvalidMessage)?;
        Self::ensure_same_owner(&t_new_credential, &t_sender)?;
        // The DS reads the virtual-client marker from the T leg only.
        t_group_state.ensure_vc_leaf_kept(t_sender_index, t_new_leaf)?;

        // Collect all removed clients except the sender
        let mut t_removed_indices = removed_clients(t_staged_commit);
        let mut pq_removed_indices = removed_clients(pq_staged_commit);
        t_removed_indices.sort_unstable();
        pq_removed_indices.sort_unstable();
        if t_removed_indices != pq_removed_indices {
            error!("T and PQ removed clients do not match");
            return Err(ResyncClientError::InvalidMessage);
        }
        let Some(sender_index_pos) = t_removed_indices
            .iter()
            .position(|&index| index == t_sender_index)
        else {
            error!(%t_sender_index, "Sender not found in removed clients");
            return Err(ResyncClientError::InvalidMessage);
        };
        let entering_credentials = t_group_state.resync_entering_credentials(
            t_new_credential,
            t_new_leaf.signature_key().as_slice(),
            &t_removed_indices,
        )?;
        t_removed_indices.swap_remove(sender_index_pos);

        // Change room state roles of removed clients to outsider (in T group)
        t_group_state.change_removed_roles_to_outsider(&t_sender, &t_removed_indices)?;

        // See the T-only variant: capture the replaced leaf's queue before the
        // profile is rekeyed, so a sibling emulator client can follow this commit.
        let sibling_queue = (!t_group_state.leaf_is_virtual_client(t_sender_index)
            && t_staged_commit
                .update_path_leaf_node()
                .is_some_and(ClientAppData::leaf_is_virtual_client))
        .then(|| t_group_state.queue_config_at(t_sender_index))
        .flatten();

        // Everything seems to be okay.
        // Now we have to update the group state and distribute.

        let ApqRetainedWelcomeInfo {
            t_retained_welcome_info,
            pq_retained_welcome_info,
        } = ApqGroupRef::from_groups(&mut t_group_state.group, &mut pq_group_state.group)
            .accept_apq_processed_message(
                t_group_state.provider.storage(),
                pq_group_state.provider.storage(),
                processed_assisted_message_plus.processed_assisted_message,
            )?;

        t_group_state.warn_about_resurrected_leaves(
            "resync_apq",
            t_removed_indices.iter().copied().chain([t_sender_index]),
            t_new_sender_index,
        );

        client_references_before
            .compare(t_group_state)
            .check_resync()?;

        t_group_state.remove_profiles(t_removed_indices);

        t_group_state.rekey_sender_profile(t_sender_index, t_new_sender_index);
        // Profiles are never maintained in PQ group state

        #[cfg(debug_assertions)]
        t_group_state.check_member_profiles("resync_apq");

        t_group_state.stage_welcome_info(t_retained_welcome_info);
        pq_group_state.stage_welcome_info_without_profile_keys(pq_retained_welcome_info);

        Ok(Unauthenticated::new(
            ResyncOutcome {
                message: SerializedMlsMessage::combine_apq(
                    processed_assisted_message_plus.t_serialized_message,
                    processed_assisted_message_plus.pq_serialized_message,
                ),
                sibling_queue,
            },
            entering_credentials,
        ))
    }
}
