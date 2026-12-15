// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

use aircommon::{
    credentials::{
        UserCredential,
        keys::{LeafSigningKeyRef, UserSigningKey},
    },
    crypto::{
        aead::{AeadEncryptable, keys::WelcomeAttributionInfoEarKey},
        signatures::signable::Signable,
    },
    messages::{
        client_ds::{AadMessage, AadPayload, GroupOperationParamsAad},
        client_ds_out::{AddUsersInfoOut, ApqGroupOperationParamsOut, GroupOperationParamsOut},
        welcome_attribution_info::{
            EncryptedWelcomeAttributionInfo, WelcomeAttributionInfoPayload,
            WelcomeAttributionInfoTbs,
        },
    },
};
use anyhow::{Context, Result, ensure};
use mls_assist::messages::AssistedMessageOut;
use openmls::{
    prelude::{
        MlsMessageOut, OpenMlsProvider, Proposal, ProtocolVersion,
        tls_codec::Serialize as TlsSerializeTrait,
    },
    treesync::errors::LeafNodeValidationError,
};

use crate::{
    contacts::{ContactAddInfos, ContactKeyPackage},
    db::access::WriteConnection,
    groups::{
        Group, GroupLegs,
        commit::{StagedGroupOperation, to_capabilities_mismatch},
        openmls_provider::AirOpenMlsProvider,
    },
};

/// One contact that has been prepared for inviting to a group.
pub(crate) struct PreparedInvitee {
    pub(crate) add_info: ContactAddInfos,
    pub(crate) wai_key: WelcomeAttributionInfoEarKey,
    pub(crate) user_credential: UserCredential,
}

impl Group {
    /// Stages a commit inviting the given contacts to join the group.
    ///
    /// Commits to the T group only, or to both groups of an APQ group.
    pub(crate) async fn stage_invite(
        &mut self,
        connection: impl WriteConnection,
        signer: &UserSigningKey,
        invitees: Vec<PreparedInvitee>,
    ) -> anyhow::Result<Result<StagedGroupOperation, LeafNodeValidationError>> {
        match self.legs()? {
            GroupLegs::T => self
                .stage_t_invite(connection, signer, invitees)
                .await
                .map(|res| res.map(StagedGroupOperation::T)),

            GroupLegs::Apq => self
                .stage_apq_invite(
                    connection,
                    LeafSigningKeyRef::User(signer),
                    signer,
                    invitees,
                    None,
                )
                .await
                .map(|res| res.map(StagedGroupOperation::Apq)),
        }
    }

    /// The T-only counterpart of [`Self::stage_apq_invite`].
    async fn stage_t_invite(
        &mut self,
        mut connection: impl WriteConnection,
        signer: &UserSigningKey,
        invitees: Vec<PreparedInvitee>,
    ) -> anyhow::Result<Result<GroupOperationParamsOut, LeafNodeValidationError>> {
        let (key_packages, wai_keys, aad_message) = self.prepare_invitees(invitees)?;
        let key_packages = key_packages
            .into_iter()
            .map(ContactKeyPackage::into_traditional)
            .collect::<Option<Vec<_>>>()
            .context("APQ key package used for traditional group invite")?;
        let vc_group_id = self.resolve_vc_emulation_group(&mut connection).await?;

        let (mls_commit, welcome_option, group_info_option) = {
            let provider = AirOpenMlsProvider::new(connection.as_mut());
            self.mls_group
                .set_aad(aad_message.tls_serialize_detached()?);
            let mut builder = self.mls_group.commit_builder().force_self_update(true);
            if let Some(group_id) = &vc_group_id {
                builder = builder.vc_emulation(provider.crypto(), provider.storage(), group_id)?;
            }
            let res = builder
                .propose_adds(key_packages)
                .load_psks(provider.storage())?
                .create_group_info(true)
                .build(provider.rand(), provider.crypto(), signer, |_| true);
            match res {
                Ok(builder) => builder.stage_commit(&provider)?.into_contents(),
                // Extract leaf node validation error if any
                Err(error) => return Ok(Err(to_capabilities_mismatch(error)?)),
            }
        };

        let group_info = group_info_option.context("No group info found")?;
        let welcome = MlsMessageOut::from_welcome(
            welcome_option.context("No welcome message found")?,
            ProtocolVersion::default(),
        );
        let commit = AssistedMessageOut::new(mls_commit, Some(group_info.into()));

        let encrypted_welcome_attribution_infos = self.encrypt_welcome_attribution_infos(
            signer,
            &welcome.tls_serialize_detached()?,
            &wai_keys,
        )?;

        let add_users_info = AddUsersInfoOut {
            welcome,
            encrypted_welcome_attribution_infos,
        };

        let params = GroupOperationParamsOut {
            commit,
            add_users_info_option: Some(add_users_info),
        };

        Ok(Ok(params))
    }

    /// Invite the given list of contacts to join the APQ group.
    ///
    /// Returns the [`ApqGroupOperationParamsOut`] as input for the pending chat operation
    /// processing.
    ///
    /// `signer` signs the MLS commit (i.e. the committer's leaf), while
    /// `wai_signer` signs the WelcomeAttributionInfo. They differ only for the
    /// self group, where the leaf is signed with a fresh key but the WAI must be
    /// signed with the real user credential key so the joiner can verify it
    /// against the sender's user credential.
    ///
    /// `app_ephemeral` rides along on the same commit when set. If `signer` is a self-group key
    /// and the corresponding credential is not in the leaf already, the new credential is put into
    /// the leaf carried by the commit.
    pub(in crate::groups) async fn stage_apq_invite(
        &mut self,
        mut connection: impl WriteConnection,
        signer: LeafSigningKeyRef<'_>,
        wai_signer: &UserSigningKey,
        invitees: Vec<PreparedInvitee>,
        app_ephemeral: Option<Proposal>,
    ) -> anyhow::Result<Result<ApqGroupOperationParamsOut, LeafNodeValidationError>> {
        let leaf_node_parameters = match signer.as_self_group() {
            Some(signer) => self.self_group_leaf_node_parameters(signer)?,
            None => None,
        };
        let (key_packages, wai_keys, aad_message) = self.prepare_invitees(invitees)?;
        let key_packages = key_packages
            .into_iter()
            .map(ContactKeyPackage::into_apq)
            .collect::<Option<Vec<_>>>()
            .context("Traditional key package used for APQ group invite")?;

        let vc_group_id = self.resolve_vc_emulation_group(&mut connection).await?;

        let provider = AirOpenMlsProvider::new(connection.as_mut());

        self.mls_group
            .set_aad(aad_message.tls_serialize_detached()?);

        let (t_mls_group, pq_mls_group) = self.apq_mls_groups_mut()?;
        let mut builder =
            apqmls::commit_builder::CommitBuilder::from_groups(t_mls_group, pq_mls_group)
                .force_self_update(true)
                .propose_adds(key_packages)
                .create_group_info(true);
        if let Some(proposal) = app_ephemeral {
            builder = builder.add_t_proposal(proposal);
        }
        if let Some((t_parameters, pq_parameters)) = leaf_node_parameters {
            builder = builder.leaf_node_parameters(t_parameters, pq_parameters);
        }
        if let Some(group_id) = vc_group_id {
            builder = builder.vc_emulation(group_id);
        }
        let bundle = match builder.finalize(&provider, &signer, |_| true, |_| true) {
            Ok(bundle) => bundle,
            // Extract leaf node validation error if any
            Err(apqmls::commit_builder::CreateCommitError::BuildCommit(error)) => {
                return Ok(Err(to_capabilities_mismatch(error)?));
            }
            Err(other) => return Err(other.into()),
        };

        ensure!(
            bundle.group_info.is_some(),
            "No group info in APQMLS bundle"
        );

        let serialized_welcome = bundle
            .welcome
            .as_ref()
            .context("No welcome in APQMLS bundle")?
            .tls_serialize_detached()?;

        let encrypted_welcome_attribution_infos =
            self.encrypt_welcome_attribution_infos(wai_signer, &serialized_welcome, &wai_keys)?;

        let params = ApqGroupOperationParamsOut {
            bundle,
            encrypted_welcome_attribution_infos,
        };

        Ok(Ok(params))
    }

    /// Collects the key packages and WAI keys of the invitees, and the AAD
    /// carrying their encrypted user profile keys.
    fn prepare_invitees(
        &self,
        invitees: Vec<PreparedInvitee>,
    ) -> Result<(
        Vec<ContactKeyPackage>,
        Vec<WelcomeAttributionInfoEarKey>,
        AadMessage,
    )> {
        let mut key_packages = Vec::with_capacity(invitees.len());
        let mut wai_keys = Vec::with_capacity(invitees.len());
        let mut new_encrypted_user_profile_keys = Vec::with_capacity(invitees.len());
        for PreparedInvitee {
            add_info,
            wai_key,
            user_credential,
        } in invitees
        {
            new_encrypted_user_profile_keys.push(
                add_info
                    .user_profile_key
                    .encrypt(&self.identity_link_wrapper_key, user_credential.user_id())?,
            );
            key_packages.push(add_info.key_package);
            wai_keys.push(wai_key);
        }

        let aad_message = AadPayload::GroupOperation(GroupOperationParamsAad {
            new_encrypted_user_profile_keys,
        })
        .into();

        Ok((key_packages, wai_keys, aad_message))
    }

    /// Signs one WelcomeAttributionInfo per invitee and encrypts it with the
    /// invitee's WAI key.
    fn encrypt_welcome_attribution_infos(
        &self,
        wai_signer: &UserSigningKey,
        serialized_welcome: &[u8],
        wai_keys: &[WelcomeAttributionInfoEarKey],
    ) -> Result<Vec<EncryptedWelcomeAttributionInfo>> {
        wai_keys
            .iter()
            .map(|wai_key| {
                let wai_payload = WelcomeAttributionInfoPayload::new(
                    wai_signer.credential().user_id().clone(),
                    self.identity_link_wrapper_key.clone(),
                );
                let wai = WelcomeAttributionInfoTbs {
                    payload: wai_payload,
                    group_id: self.group_id().clone(),
                    welcome: serialized_welcome.to_vec(),
                }
                .sign(wai_signer)?;
                Ok(wai.encrypt(wai_key)?)
            })
            .collect()
    }
}
