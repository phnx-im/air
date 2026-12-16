// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

use airapiclient::ds_api::DsGroupReservation;
#[cfg(any(test, feature = "test_utils"))]
use aircommon::credentials::LeafCredentialError;
use aircommon::{
    credentials::{
        LeafCredential,
        keys::{LeafSigningKeyRef, SelfGroupSigningKey, UserSigningKey},
    },
    crypto::{aead::keys::IdentityLinkWrapperKey, indexed_aead::keys::UserProfileKey},
    messages::{client_ds::AadMessage, client_ds_out::ApqGroupOperationParamsOut},
    time::TimeStamp,
};
use airprotos::client::{
    group::GroupData,
    virtual_client::{
        VirtualClientAction, VirtualClientCommitData, extract_virtual_client_commit_data,
    },
};
use anyhow::{Context, anyhow, bail, ensure};
use openmls::{
    components::vc_derivation_info::{KeyPackageUpload, process_vc_key_package_upload},
    group::GroupId,
    prelude::{LeafNodeIndex, ProcessedMessage, Proposal},
};
use openmls_traits::OpenMlsProvider;
use tls_codec::Serialize;
use tracing::{debug, warn};
use uuid::Uuid;

use crate::{
    Chat, ChatId, ChatMessage, SystemMessage,
    chats::ChatAttributes,
    clients::{CoreUser, own_client_info::OwnClientInfo},
    db::access::{ReadConnection, ReadTransaction, WriteConnection, WriteDbTransaction},
    groups::{
        Group, NewGroupContext, PreparedInvitee, VerifiedGroup,
        openmls_provider::AirOpenMlsProvider, self_group_message_key,
    },
    key_stores::{
        HeterogeneousVcKeyPackageBatch,
        indexed_keys::StorableIndexedKey,
        key_package_refs::{delete_orphaned_key_packages, mark_key_packages_as_live},
    },
};

#[derive(Debug)]
pub struct SelfGroup {
    group: Group,
}

#[derive(Debug, thiserror::Error)]
#[error("self group not joined yet")]
pub(crate) struct SelfGroupNotJoinedYet;

impl SelfGroup {
    #[cfg(test)]
    pub(crate) fn new_for_test(group: Group) -> Self {
        Self { group }
    }

    pub(crate) fn group(&self) -> &Group {
        &self.group
    }

    pub(crate) fn group_mut(&mut self) -> &mut Group {
        &mut self.group
    }

    pub(crate) fn into_verified_group(self) -> VerifiedGroup {
        VerifiedGroup(self.group)
    }

    pub(crate) async fn load(mut connection: impl ReadConnection) -> sqlx::Result<Option<Self>> {
        if let Some(group_id) = OwnClientInfo::load_self_group_id(&mut connection).await? {
            match Group::load(connection, &group_id).await? {
                Some(group) => Ok(Some(SelfGroup { group })),
                None => Ok(None),
            }
        } else {
            Ok(None)
        }
    }

    /// Load the self-group and checks whether devices are linked.
    ///
    /// The logic differs slightly from `SelfGroup::load` and covers an extra use-case where a self-group ID
    /// is registered in `OwnClientInfo` but the MLS group doesn't exist yet. This only happens during linking
    /// when the Welcome hasn't been received or processed yet.
    pub(crate) async fn load_and_check_if_has_linked_device(
        mut connection: impl ReadConnection,
    ) -> sqlx::Result<bool> {
        let Some(group_id) = OwnClientInfo::load_self_group_id(&mut connection).await? else {
            return Ok(false);
        };

        match Group::load(connection, &group_id).await? {
            None => Ok(true), // Welcome not processed yet, assuming multiple devices.
            Some(group) => Ok(Self { group }.has_linked_devices()),
        }
    }

    /// The chat of the self group, if there is one.
    pub(crate) async fn load_chat(mut txn: impl ReadTransaction) -> sqlx::Result<Option<Chat>> {
        let Some(group_id) = OwnClientInfo::load_self_group_id(&mut txn).await? else {
            return Ok(None);
        };
        Chat::load_by_group_id(txn, &group_id).await
    }

    pub fn group_id(&self) -> &GroupId {
        self.group.group_id()
    }

    /// The client ids of all leaves in this group, in member order.
    pub fn client_ids(&self) -> anyhow::Result<Vec<Uuid>> {
        self.group
            .mls_group()
            .members()
            .map(
                |member| match LeafCredential::from_credential(&member.credential)? {
                    LeafCredential::SelfGroup(credential) => Ok(credential.client_id()),
                    LeafCredential::User(_) => {
                        bail!("a self-group leaf carries a user credential")
                    }
                },
            )
            .collect()
    }

    /// Whether other devices share this self group. Every user has a self
    /// group, so its existence alone says nothing about linked devices.
    pub(crate) fn has_linked_devices(&self) -> bool {
        self.group.mls_group().members().nth(1).is_some()
    }

    /// The parsed leaf credentials of the self-group members, in member order.
    #[cfg(any(test, feature = "test_utils"))]
    pub fn credentials(&self) -> Result<Vec<LeafCredential>, LeafCredentialError> {
        self.group
            .mls_group()
            .members()
            .map(|member| LeafCredential::from_credential(&member.credential))
            .collect()
    }

    /// The parsed leaf credential of the own T leaf.
    #[cfg(any(test, feature = "test_utils"))]
    pub fn own_credential(&self) -> anyhow::Result<LeafCredential> {
        let own_leaf = self
            .group
            .mls_group()
            .own_leaf_node()
            .context("no own leaf node")?;
        Ok(LeafCredential::from_credential(own_leaf.credential())?)
    }

    /// The serialized contents of the PQ leaf credentials, in member order.
    #[cfg(any(test, feature = "test_utils"))]
    pub fn pq_credential_contents(&self) -> anyhow::Result<Vec<Vec<u8>>> {
        Ok(self
            .group
            .pq
            .as_ref()
            .context("self group without a PQ leg")?
            .mls_group
            .members()
            .map(|member| member.credential.serialized_content().to_vec())
            .collect())
    }

    /// Stages an empty self-update commit on the self-group carrying a [`KeyPackageUpload`] in its
    /// SafeAAD.
    ///
    /// The DS extracts the hint from the T commit and asks the QS to promote the previously staged
    /// key packages.
    pub(crate) fn stage_key_package_upload(
        &mut self,
        mut connection: impl WriteConnection,
        signer: &SelfGroupSigningKey,
        upload: KeyPackageUpload,
    ) -> anyhow::Result<ApqGroupOperationParamsOut> {
        let leaf_node_parameters = self.group.self_group_leaf_node_parameters(signer)?;
        let provider = AirOpenMlsProvider::new(connection.as_mut());
        let (t_mls_group, pq_mls_group) = self.group.apq_mls_groups_mut()?;

        // SafeAAD hint the DS extracts from the T commit to trigger promotion.
        let commit_data =
            VirtualClientCommitData::new(vec![VirtualClientAction::KeyPackageUpload(upload)])?;
        t_mls_group.set_safe_aad(vec![commit_data.to_safe_aad_item()?])?;

        // Regular AAD tail (required by DS commit validation)
        let aad = AadMessage::empty_group_operation().tls_serialize_detached()?;
        t_mls_group.set_aad(aad);

        let mut builder =
            apqmls::commit_builder::CommitBuilder::from_groups(t_mls_group, pq_mls_group)
                .force_self_update(true)
                .create_group_info(true);
        if let Some((t_parameters, pq_parameters)) = leaf_node_parameters {
            builder = builder.leaf_node_parameters(t_parameters, pq_parameters);
        }
        let bundle = builder.finalize(&provider, signer, |_| true, |_| true)?;

        ensure!(
            bundle.group_info.is_some(),
            "No group info in APQMLS bundle"
        );

        Ok(ApqGroupOperationParamsOut {
            bundle,
            encrypted_welcome_attribution_infos: Default::default(),
        })
    }

    /// Stages a commit adding the given devices' leaves.
    ///
    /// The commit is signed with `signer`, the welcome attribution infos with
    /// `wai_signer`. `app_ephemeral` rides along on the same commit when set.
    pub(crate) async fn stage_add_clients(
        &mut self,
        connection: impl WriteConnection,
        signer: &SelfGroupSigningKey,
        wai_signer: &UserSigningKey,
        invitees: Vec<PreparedInvitee>,
        app_ephemeral: Option<Proposal>,
    ) -> anyhow::Result<ApqGroupOperationParamsOut> {
        self.group
            .stage_apq_invite(
                connection,
                LeafSigningKeyRef::SelfGroup(signer),
                wai_signer,
                invitees,
                app_ephemeral,
            )
            .await?
            .map_err(|validation| anyhow!("self-group invite leaf validation: {validation:?}"))
    }

    /// Stages a commit removing the self-group leaves with the given client ids.
    pub(crate) async fn stage_apq_remove_clients(
        &mut self,
        mut connection: impl WriteConnection,
        signer: &SelfGroupSigningKey,
        mut client_ids: Vec<Uuid>,
    ) -> anyhow::Result<ApqGroupOperationParamsOut> {
        let mut remove_indices = Vec::with_capacity(client_ids.len());
        for member in self.group.mls_group.members() {
            let LeafCredential::SelfGroup(credential) =
                LeafCredential::from_credential(&member.credential)?
            else {
                bail!("a self-group leaf carries a user credential");
            };
            if let Some(idx) = client_ids
                .iter()
                .position(|id| id == &credential.client_id())
            {
                remove_indices.push(member.index);
                client_ids.swap_remove(idx);
            }
            if client_ids.is_empty() {
                break;
            }
        }
        ensure!(
            client_ids.is_empty(),
            "clients to remove are not in the self group: {client_ids:?}"
        );

        let vc_group_id = self
            .group
            .resolve_vc_emulation_group(&mut connection)
            .await?;
        let leaf_node_parameters = self.group.self_group_leaf_node_parameters(signer)?;
        let provider = AirOpenMlsProvider::new(connection.as_mut());
        let (t_mls_group, pq_mls_group) = self.group.apq_mls_groups_mut()?;

        let aad = AadMessage::empty_group_operation().tls_serialize_detached()?;
        t_mls_group.set_aad(aad);

        let mut builder =
            apqmls::commit_builder::CommitBuilder::from_groups(t_mls_group, pq_mls_group)
                .force_self_update(true)
                .propose_removals(remove_indices)
                .create_group_info(true);
        if let Some((t_parameters, pq_parameters)) = leaf_node_parameters {
            builder = builder.leaf_node_parameters(t_parameters, pq_parameters);
        }
        if let Some(group_id) = vc_group_id {
            builder = builder.vc_emulation(group_id);
        }
        let bundle = builder.finalize(&provider, signer, |_| true, |_| true)?;

        debug_assert!(bundle.welcome.is_none());
        ensure!(
            bundle.group_info.is_some(),
            "No group info in APQMLS bundle"
        );

        Ok(ApqGroupOperationParamsOut {
            bundle,
            encrypted_welcome_attribution_infos: Vec::new(),
        })
    }
}

impl CoreUser {
    /// Creates the self group if this client never had one. A client that is
    /// still joining one (linked, Welcome not processed yet) is left alone.
    pub async fn ensure_self_group(&self) -> anyhow::Result<SelfGroup> {
        let _guard = self.inner.self_group_creation.lock().await;

        // Only create a new self-group if we don't have one and don't expect one (from the linking phase).
        let self_group = if let Some(group_id) =
            OwnClientInfo::load_self_group_id(self.db().read().await?).await?
        {
            match Group::load(self.db().read().await?, &group_id).await? {
                Some(group) => SelfGroup { group },
                None => return Err(SelfGroupNotJoinedYet.into()),
            }
        } else {
            match Box::pin(self.create_self_group()).await? {
                Some(group) => SelfGroup { group },
                None => Box::pin(SelfGroup::load(self.db().read().await?))
                    .await?
                    .context("self group created by another process is missing")?,
            }
        };

        // Make sure we surface the chat in the app
        let self_group_id = self_group.group_id();
        if ChatId::load_from_group_id(self.db().read().await?, self_group_id)
            .await?
            .is_none()
        {
            self.db()
                .with_write_transaction(async |txn| {
                    self.create_self_chat(txn, self_group_id.clone()).await
                })
                .await?;
        }

        Ok(self_group)
    }

    /// Returns `None` if another process loading this client created the self
    /// group first.
    async fn create_self_group(&self) -> anyhow::Result<Option<Group>> {
        let api_client = self.api_client()?;

        let identity_link_wrapper_key = IdentityLinkWrapperKey::random()?;
        // The self chat's title is constant, so the group carries no profile.
        let group_data = GroupData::empty();

        // Self-group leaves carry a SelfGroupCredential that identifies the device by its client
        // id and are signed by a per-device key. The creation itself is authenticated by the user
        // signing key that opens the creation stream.
        let key_store = self.key_store();
        let client_id = OwnClientInfo::load(self.db().read().await?)
            .await?
            .client_id;
        let self_group_signing_key =
            SelfGroupSigningKey::generate(client_id, &key_store.signing_key)?;

        // Reserve group IDs. Local work that doesn't need them is done above, because the
        // creation stream stays open until the group is created.
        let provision_group_profile_size = None;
        let (reservation, creator) = api_client
            .ds_prepare_group_creation(&key_store.signing_key, provision_group_profile_size)
            .await?;
        let DsGroupReservation {
            group_id,
            pq_group_id,
            ..
        } = reservation;

        let group_signer = LeafSigningKeyRef::SelfGroup(&self_group_signing_key);
        let own_user_id = self.user_id().clone();
        let client_reference = self.create_own_client_reference()?;
        let (group, partial_params, user_profile_key) = self
            .db()
            .with_write_transaction(async |txn| -> anyhow::Result<_> {
                let (group, partial_params) = Group::create_apq_group(
                    &mut *txn,
                    group_signer,
                    own_user_id,
                    identity_link_wrapper_key,
                    group_id,
                    pq_group_id,
                    NewGroupContext::SelfGroup(group_data),
                    // The self group is the emulation group itself, not a
                    // virtual client of one.
                    None,
                    Some(&client_reference),
                )?;

                let user_profile_key = UserProfileKey::load_own(&mut *txn).await?;

                group.store(&mut *txn).await?;

                Ok((group, partial_params, user_profile_key))
            })
            .await?;

        let encrypted_user_profile_key =
            user_profile_key.encrypt(group.identity_link_wrapper_key(), self.user_id())?;
        let mut params = partial_params.into_params(client_reference, encrypted_user_profile_key);
        // Self-group leaves carry no user credential, so the DS takes the creator from this one.
        // It must belong to the user that opened the creation stream.
        params.creator_user_credential = Some(key_store.signing_key.credential().clone());

        // Create group on the server
        if let Err(error) = creator.create(params, group.group_state_ear_key()).await {
            self.db()
                .with_write_transaction(async |txn| -> anyhow::Result<()> {
                    Group::delete_from_db(&mut *txn, group.group_id()).await?;
                    Ok(())
                })
                .await?;
            return Err(error.into());
        }

        let claimed = self
            .db()
            .with_write_transaction(async |txn| -> anyhow::Result<bool> {
                if OwnClientInfo::claim_self_group(
                    &mut *txn,
                    group.group_id(),
                    &self_group_signing_key,
                )
                .await?
                {
                    return Ok(true);
                }
                Group::delete_from_db(&mut *txn, group.group_id()).await?;
                Ok(false)
            })
            .await?;
        if !claimed {
            // The group stays on the DS with only our leaf.
            warn!(
                group_id = ?group.group_id(),
                "another process created the self group first, discarding ours"
            );
            return Ok(None);
        }

        Ok(Some(group))
    }

    pub(crate) async fn create_self_chat(
        &self,
        mut connection: impl WriteConnection,
        group_id: GroupId,
    ) -> anyhow::Result<ChatId> {
        let chat = Chat::new_group_chat(
            group_id,
            ChatAttributes {
                title: "Notes to self".to_owned(),
                picture: None,
            },
        );
        chat.store(&mut connection).await?;
        let system_message = ChatMessage::new_system_message(
            chat.id(),
            TimeStamp::now(),
            SystemMessage::SelfChatCreated,
        );
        system_message.store(&mut connection).await?;
        debug!("Created the missing self chat");

        Ok(chat.id())
    }

    /// Resets the self group and its chat from the local database only.
    pub async fn danger_reset_self_group(&self) -> anyhow::Result<()> {
        self.db()
            .with_write_transaction(async |txn| -> sqlx::Result<()> {
                let Some(group_id) = OwnClientInfo::load_self_group_id(&mut *txn).await? else {
                    return Ok(());
                };
                if let Some(chat_id) = ChatId::load_from_group_id(&mut *txn, &group_id).await? {
                    Chat::delete(&mut *txn, chat_id).await?;
                }
                Group::delete_from_db(&mut *txn, &group_id).await?;
                self_group_message_key::persistence::delete(&mut *txn, &group_id).await?;
                OwnClientInfo::clear_self_group(txn).await?;
                Ok(())
            })
            .await?;

        Box::pin(self.ensure_self_group())
            .await
            .context("self group erased, but recreating it failed")?;
        Ok(())
    }
}

impl Group {
    /// Processes a sibling's [`KeyPackageUpload`] announced in the SafeAAD of
    /// a self-group commit: derives the sibling's key package material from
    /// the shared operation tree and marks the announced refs as the new live
    /// set.
    ///
    /// A no-op for commits without the component. Only the self-group may
    /// carry it.
    pub(crate) async fn process_vc_key_package_upload_aad(
        &mut self,
        txn: &mut WriteDbTransaction<'_>,
        processed_message: &ProcessedMessage,
        sender_index: LeafNodeIndex,
    ) -> anyhow::Result<()> {
        let Some(commit_data) = extract_virtual_client_commit_data(processed_message)? else {
            return Ok(());
        };

        let own_client_info = OwnClientInfo::load(&mut *txn).await?;
        ensure!(
            own_client_info.self_group_id.as_ref() == Some(self.group_id()),
            "virtual-client component outside the self-group"
        );

        for upload in commit_data.key_package_uploads() {
            ensure!(
                upload.leaf_index == sender_index,
                "KeyPackageUpload for a leaf other than the sender"
            );
            ensure!(
                upload.leaf_index != self.mls_group().own_leaf_index(),
                "Sibling KeyPackageUpload from own leaf"
            );

            {
                let provider = AirOpenMlsProvider::new(txn.as_mut());
                let epoch_id = self
                    .mls_group()
                    .newest_vc_derivation_epoch(provider.storage())?
                    .context("self group has no derivation epoch")?;
                ensure!(
                    epoch_id == upload.epoch_id,
                    "KeyPackageUpload references a foreign emulation epoch"
                );
                process_vc_key_package_upload(&provider, upload)?;
            }

            // The sibling's batch replaces the served set; track it as live.
            let (plain_refs, apq_refs) =
                HeterogeneousVcKeyPackageBatch::split_vc_batch_refs(&upload.key_package_info)?;
            mark_key_packages_as_live(&mut *txn, &plain_refs, false).await?;
            mark_key_packages_as_live(&mut *txn, &apq_refs, true).await?;
            delete_orphaned_key_packages(&mut *txn).await?;
        }

        Ok(())
    }
}
