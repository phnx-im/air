// SPDX-FileCopyrightText: 2023 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

pub(crate) mod application_message;
pub(crate) mod client_auth_info;
pub(crate) mod client_references;
pub(crate) mod commit;
pub(crate) mod compatibility;
pub(crate) mod connection_psk;
pub(crate) mod create;
pub(crate) mod credentials;
pub(crate) mod debug_info;
// TODO: Allowing dead code here for now. We'll need diffs when we start
// rotating keys.
#[allow(dead_code)]
pub(crate) mod diff;
pub(crate) mod ds_creation;
pub(crate) mod ds_teardown;
pub(crate) mod error;
pub(crate) mod group_bootstrap;
pub(crate) mod group_data;
pub(crate) mod join;
pub(crate) mod openmls_provider;
pub(crate) mod pending_creation;
pub(crate) mod persistence;
pub(crate) mod process;
pub(crate) mod room_state;
pub(crate) mod self_group;
pub(crate) mod self_group_message_key;
#[cfg(feature = "test_utils")]
mod test_utils;
pub(crate) mod vc_epoch_retention;

use chrono::{DateTime, Duration, Utc};
pub(crate) use commit::{invite::PreparedInvitee, update::client_reference_extension};
pub(crate) use create::{NewGroupContext, PartialCreateGroupParams};
pub(crate) use ds_teardown::{
    handle_group_closed_on_ds, handle_group_gone_on_ds, handle_group_not_found_on_ds,
};
pub(crate) use error::*;
pub(crate) use join::{
    DecryptedProfileInfos, ProfileInfo, external::ConnectionGroupJoin, welcome::JoinSigners,
};
pub(crate) use persistence::VerifiedGroup;

use aircommon::{
    credentials::LeafCredential,
    crypto::aead::keys::{GroupStateEarKey, IdentityLinkWrapperKey},
    identifiers::UserId,
    time::TimeStamp,
};
use airprotos::client::app_data::ClientAppData;
use anyhow::{Context, Result, bail, ensure};
use apqmls::extension::ApqInfo;
use mimi_room_policy::VerifiedRoomState;
use openmls::{
    group::GroupEpoch,
    prelude::{GroupId, LeafNodeIndex, MlsGroup},
};
use thiserror::Error;
use tracing::error;

use crate::{
    ChatId,
    db::access::WriteConnection,
    groups::{application_message::SendMessageCollisionKey, diff::StagedGroupDiff},
};

/// Part of the [`Group`] that is only used for the post-quantum group.
#[derive(Debug)]
pub(crate) struct PqGroup {
    mls_group: MlsGroup,
    self_updated_at: Option<TimeStamp>,
}

impl PqGroup {
    pub(crate) fn group_id(&self) -> &GroupId {
        self.mls_group.group_id()
    }
}

/// A chat group as seen by this client.
///
/// `Group` bundles MLS state (`mls_group` and, for APQ groups, `pq`) with the
/// Air-level secrets and policy state that ride alongside MLS.
///
#[derive(Debug)]
pub(crate) struct Group {
    identity_link_wrapper_key: IdentityLinkWrapperKey,
    group_state_ear_key: GroupStateEarKey,
    mls_group: MlsGroup,
    /// `room_state` is the Air/MIMI room policy state. It must be advanced
    /// together with MLS proposal/commit application (see
    /// [`Group::apply_staged_operations_to_room_state`] and
    /// [`Group::merge_pending_commit`]).
    room_state: VerifiedRoomState,
    pending_diff: Option<StagedGroupDiff>, // Currently unused, but we're keeping it for later
    /// The time at which the user self-updated their key material in this group the last time
    self_updated_at: Option<TimeStamp>,
    pq: Option<PqGroup>,
    /// Set when a commit send fails non-transiently. Cleared on merge or discard.
    pending_commit_failed: bool,
    /// Symmetric key used as the PRK for collision-detection tag derivation.
    ///
    /// Set by the application on every group epoch change.
    send_message_collision_key: Option<SendMessageCollisionKey>,
    /// The user id of this client. Used to resolve the owner of self-group leaves, which carry no
    /// user identity of their own.
    own_user_id: UserId,
}

impl Group {
    /// Creates a new group with self updated at set to now.
    pub(super) fn new(
        identity_link_wrapper_key: IdentityLinkWrapperKey,
        group_state_ear_key: GroupStateEarKey,
        mls_group: MlsGroup,
        pq_mls_group: Option<MlsGroup>,
        room_state: VerifiedRoomState,
        own_user_id: UserId,
    ) -> Self {
        let now = TimeStamp::now();
        let pq = pq_mls_group.map(|mls_group| PqGroup {
            mls_group,
            self_updated_at: Some(now),
        });
        Self {
            identity_link_wrapper_key,
            group_state_ear_key,
            mls_group,
            room_state,
            pending_diff: None,
            self_updated_at: Some(now),
            pq,
            pending_commit_failed: false,
            send_message_collision_key: None,
            own_user_id,
        }
    }

    pub(crate) fn mls_group(&self) -> &MlsGroup {
        &self.mls_group
    }

    #[cfg(test)]
    pub(crate) fn mls_group_mut(&mut self) -> &mut MlsGroup {
        &mut self.mls_group
    }

    #[cfg(test)]
    pub(crate) fn pq_mls_group(&self) -> Option<&MlsGroup> {
        self.pq.as_ref().map(|pq| &pq.mls_group)
    }

    pub(crate) fn pq_epoch(&self) -> Option<GroupEpoch> {
        self.pq.as_ref().map(|pq| pq.mls_group.epoch())
    }

    /// Returns whether and which legs are due for a self-update.
    pub(crate) fn due_self_update(
        &self,
        now: DateTime<Utc>,
        t_update_interval: Duration,
        pq_update_interval: Duration,
    ) -> Result<Option<GroupLegs>, InconsistentGroupLegs> {
        let legs = self.legs()?;
        if let GroupLegs::Apq = legs {
            let pq_self_update_at: DateTime<Utc> = self
                .pq
                .as_ref()
                .and_then(|pq| pq.self_updated_at.map(From::from))
                .unwrap_or_default();
            let pq_due = pq_self_update_at + pq_update_interval < now;
            if pq_due {
                return Ok(Some(GroupLegs::Apq));
            }
        }
        let t_self_update_at: DateTime<Utc> =
            self.self_updated_at.map(From::from).unwrap_or_default();
        let t_due = t_self_update_at + t_update_interval < now;
        Ok(t_due.then_some(GroupLegs::T))
    }

    /// Returns the PQ group ID of this group, if it is an APQ group.
    ///
    /// The ID is read from the APQMLS component in the T group's context extensions, so it is
    /// available even when the local PQ group state is missing (e.g. after a legacy T-only resync).
    pub(crate) fn pq_group_id(&self) -> Option<GroupId> {
        let info = ApqInfo::from_extensions(self.mls_group.extensions())
            .inspect_err(|error| error!(%error, "Failed to parse APQMLS component"))
            .ok()??;
        Some(info.pq_session_group_id)
    }

    pub(crate) async fn mark_commit_failed(
        &mut self,
        mut connection: impl WriteConnection,
    ) -> sqlx::Result<()> {
        if !self.pending_commit_failed {
            error!(group_id = ?self.group_id(), "Group is desynced");
            self.pending_commit_failed = true;
            self.store_pending_commit_failed(&mut connection).await?;

            if let Some(chat_id) =
                ChatId::load_from_group_id(&mut connection, self.group_id()).await?
            {
                connection.notifier().update(chat_id);
            }
        }

        Ok(())
    }

    pub(crate) async fn clear_commit_failed(
        &mut self,
        mut connection: impl WriteConnection,
    ) -> sqlx::Result<()> {
        if self.pending_commit_failed {
            self.pending_commit_failed = false;
            self.store_pending_commit_failed(&mut connection).await?;

            if let Some(chat_id) =
                ChatId::load_from_group_id(&mut connection, self.group_id()).await?
            {
                connection.notifier().update(chat_id);
            }
        }
        Ok(())
    }

    /// Returns mutable references to the T MLS group and the PQ MLS group
    /// together, for callers that need to pass both into
    /// [`apqmls::commit_builder::CommitBuilder::from_groups`]. Errors for
    /// non-APQ groups.
    fn apq_mls_groups_mut(&mut self) -> Result<(&mut MlsGroup, &mut MlsGroup)> {
        if let GroupLegs::T = self.legs()? {
            bail!("not an APQ group");
        }
        let Self { mls_group, pq, .. } = self;
        let pq = pq.as_mut().context("No PQ group found")?;
        Ok((mls_group, &mut pq.mls_group))
    }

    /// Whether either leg holds a proposal that has not been committed yet.
    pub(crate) fn has_pending_proposals(&self) -> bool {
        self.mls_group.pending_proposals().next().is_some()
            || self
                .pq
                .as_ref()
                .is_some_and(|pq| pq.mls_group.pending_proposals().next().is_some())
    }

    /// Whether either leg holds a commit that has not been merged yet.
    pub(crate) fn has_pending_commit(&self) -> bool {
        self.mls_group.pending_commit().is_some()
            || self
                .pq
                .as_ref()
                .is_some_and(|pq| pq.mls_group.pending_commit().is_some())
    }

    /// Errors if this group (or its PQ counterpart, for APQ groups) has a
    /// pending commit.
    pub(crate) fn ensure_clean(&self) -> Result<()> {
        ensure!(
            self.mls_group.pending_commit().is_none(),
            "Room already had a pending commit"
        );
        if let Some(pq) = self.pq.as_ref() {
            ensure!(
                pq.mls_group.pending_commit().is_none(),
                "PQ Room already had a pending commit"
            );
        }
        Ok(())
    }

    /// Returns the [`ClientAppData`] from the leaf node of the given member, or `None` if the
    /// member is not in the group or its leaf carries no Air component.
    pub(crate) fn member_app_data(&self, user_id: &UserId) -> Option<ClientAppData> {
        let member = self.mls_group.members().find(|m| {
            LeafCredential::from_credential(&m.credential)
                .map(|c| c.user_id(self.own_user_id()) == user_id)
                .unwrap_or(false)
        })?;

        let leaf_node = self.mls_group.public_group().leaf(member.index)?;
        ClientAppData::from_leaf(leaf_node)
    }

    /// Get a reference to the group's group id.
    pub(crate) fn group_id(&self) -> &GroupId {
        self.mls_group().group_id()
    }

    pub(crate) fn own_user_id(&self) -> &UserId {
        &self.own_user_id
    }

    pub(crate) fn group_state_ear_key(&self) -> &GroupStateEarKey {
        &self.group_state_ear_key
    }

    pub(crate) fn identity_link_wrapper_key(&self) -> &IdentityLinkWrapperKey {
        &self.identity_link_wrapper_key
    }

    pub(crate) fn own_index(&self) -> LeafNodeIndex {
        self.mls_group().own_leaf_index()
    }

    /// Whether our leaf in this group is operated by a virtual client, i.e. it is
    /// shared with sibling emulator clients.
    pub(crate) fn own_leaf_is_virtual_client(&self) -> bool {
        self.mls_group()
            .own_leaf_node()
            .is_some_and(ClientAppData::leaf_is_virtual_client)
    }

    /// Classifies which groups a commit of this group should advance.
    ///
    /// Errors if the APQInfo component and the local PQ group state disagree.
    pub(crate) fn legs(&self) -> Result<GroupLegs, InconsistentGroupLegs> {
        // Note: pq_group_id() parses ApqInfo
        match (self.pq_group_id().is_some(), self.pq.is_some()) {
            (true, true) => Ok(GroupLegs::Apq),
            (false, false) => Ok(GroupLegs::T),
            (true, false) => Err(InconsistentGroupLegs::MissingPq),
            (false, true) => Err(InconsistentGroupLegs::PqLegWithoutInfo),
        }
    }
}

pub(crate) enum GroupLegs {
    T,
    Apq,
}

impl GroupLegs {
    pub(crate) fn is_apq(&self) -> bool {
        match self {
            GroupLegs::T => false,
            GroupLegs::Apq => true,
        }
    }
}

#[derive(Debug, Error, displaydoc::Display)]
pub(crate) enum InconsistentGroupLegs {
    /// ApqInfo is present but the PQ leg is missing
    MissingPq,
    /// PQ leg present without ApqInfo
    PqLegWithoutInfo,
}
