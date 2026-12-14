// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

use aircommon::{
    credentials::keys::{LeafSigningKeyRef, SelfGroupSigningKey},
    identifiers::QsReference,
    messages::{
        client_ds::AadMessage,
        client_ds_out::{ApqGroupOperationParamsOut, GroupOperationParamsOut},
    },
    mls_group_config::{
        GROUP_DATA_EXTENSION_TYPE, QS_CLIENT_REFERENCE_EXTENSION_TYPE,
        default_leaf_node_capabilities, self_group_leaf_node_capabilities,
    },
};
use airprotos::client::{
    app_data::{ClientAppData, GroupAppData, GroupAppDataExt},
    group::GroupData,
};
use anyhow::{Context, Result, anyhow, bail, ensure};
use mls_assist::messages::AssistedMessageOut;
use openmls::{
    component::ComponentData,
    group::GroupContext,
    prelude::{
        AppDataDictionaryExtension, AppDataUpdateProposal, Capabilities, CredentialWithKey,
        Extension, Extensions, LeafNode, LeafNodeParameters, OpenMlsProvider, Proposal,
        UnknownExtension, tls_codec::Serialize as TlsSerializeTrait,
    },
};

use crate::{
    chats::GroupDataExt,
    db::access::WriteDbTransaction,
    groups::{
        Group, GroupLegs, commit::StagedGroupOperation, group_data::ProfileMigration,
        openmls_provider::AirOpenMlsProvider,
    },
    job::chat_operation::DerivationEpoch,
};

impl Group {
    /// Stages a self-update, optionally changing the group data.
    ///
    /// `legs` are the groups to update. An APQ group also gets an update of
    /// both groups if it has pending proposals. Errors if `legs` is
    /// [`GroupLegs::Apq`] but the group is not an APQ group.
    pub(crate) async fn update(
        &mut self,
        txn: &mut WriteDbTransaction<'_>,
        signer: LeafSigningKeyRef<'_>,
        new_group_data: Option<GroupData>,
        derivation_epoch: DerivationEpoch,
        own_client_reference: &QsReference,
        legs: GroupLegs,
    ) -> Result<StagedGroupOperation> {
        let full = match (self.legs()?, legs) {
            (GroupLegs::Apq, GroupLegs::Apq) => true,
            (GroupLegs::Apq, GroupLegs::T) => self.has_pending_proposals(),
            (GroupLegs::T, GroupLegs::T) => false,
            (GroupLegs::T, GroupLegs::Apq) => bail!("APQ update of a non-APQ group"),
        };
        if full {
            self.apq_update(
                txn,
                signer,
                new_group_data,
                derivation_epoch,
                own_client_reference,
            )
            .await
            .map(StagedGroupOperation::Apq)
        } else {
            self.t_update(
                txn,
                signer,
                new_group_data,
                derivation_epoch,
                own_client_reference,
            )
            .await
            .map(StagedGroupOperation::T)
        }
    }

    async fn t_update(
        &mut self,
        txn: &mut WriteDbTransaction<'_>,
        signer: LeafSigningKeyRef<'_>,
        new_group_data: Option<GroupData>,
        derivation_epoch: DerivationEpoch,
        own_client_reference: &QsReference,
    ) -> Result<GroupOperationParamsOut> {
        let aad = AadMessage::empty_group_operation().tls_serialize_detached()?;

        let GroupContextChanges {
            extensions,
            components,
        } = self.group_context_changes(new_group_data)?;

        let credential = match signer.as_self_group() {
            Some(signer) => self.unpublished_self_group_credential(signer)?,
            None => None,
        };
        let own_leaf_node = self.mls_group.own_leaf_node().context("No own leaf node")?;
        let leaf_node_parameters = Self::update_leaf_node_extensions(
            own_leaf_node.extensions(),
            self.own_leaf_capabilities(),
            self.is_self_group().then_some(own_client_reference),
            credential,
        )?;

        // A leaf shared with sibling emulator clients must be replaced with key
        // material derived from the emulation epoch, or the siblings cannot
        // rederive it and drop out of the group.
        let vc_group_id = self.resolve_vc_emulation_group(&mut *txn).await?;

        self.mls_group.set_aad(aad);
        let (mls_message, group_info) = {
            let provider = AirOpenMlsProvider::new(txn.as_mut());

            let mut builder = self.mls_group.commit_builder();
            if let Some(extensions) = extensions {
                builder = builder.propose_group_context_extensions(extensions)?;
            };

            let mut builder = builder
                .force_self_update(true)
                .leaf_node_parameters(leaf_node_parameters)
                .derivation_epoch(derivation_epoch.rotates());
            if let Some(group_id) = &vc_group_id {
                builder = builder.vc_emulation(provider.crypto(), provider.storage(), group_id)?;
            }

            for component in &components {
                builder = builder.add_proposal(Proposal::AppDataUpdate(Box::new(
                    AppDataUpdateProposal::update(component.id(), component.data().to_vec()),
                )));
            }

            let mut builder = builder.load_psks(provider.storage())?;

            if !components.is_empty() {
                let mut updater = builder.app_data_dictionary_updater();
                for component in components {
                    updater.set(component);
                }
                builder.with_app_data_dictionary_updates(updater.changes());
            }

            let (mls_message, _welcome_option, group_info_option) = builder
                .create_group_info(true)
                .build(provider.rand(), provider.crypto(), &signer, |_| true)?
                .stage_commit(&provider)?
                .into_contents();

            (
                mls_message,
                group_info_option.ok_or_else(|| anyhow!("No group info after commit"))?,
            )
        };

        let commit = AssistedMessageOut::new(mls_message, Some(group_info.into()));
        Ok(GroupOperationParamsOut {
            commit,
            add_users_info_option: None,
        })
    }

    fn group_context_changes(
        &self,
        new_group_data: Option<GroupData>,
    ) -> Result<GroupContextChanges> {
        if self.needs_profile_migration() {
            let group_data = match new_group_data {
                Some(group_data) => group_data,
                None => self.group_data()?.unwrap_or_else(GroupData::empty),
            };
            let ProfileMigration {
                extensions,
                components,
            } = self.prepare_profile_migration(group_data)?;
            return Ok(GroupContextChanges {
                extensions: Some(extensions),
                components,
            });
        }

        let Some(group_data) = new_group_data else {
            return Ok(Default::default());
        };

        let extensions = self.mls_group().extensions();
        if extensions.has_group_profile_component() {
            let mut app_data =
                GroupAppData::from_group_context(extensions).context("Invalid group app data")?;
            app_data.profile = Some(group_data.into_component());
            Ok(GroupContextChanges {
                extensions: None,
                components: app_data.to_components(extensions)?,
            })
        } else {
            // Not migratable, `needs_profile_migration` logged why
            let mut extensions = extensions.clone();
            extensions.add_or_replace(Extension::Unknown(
                GROUP_DATA_EXTENSION_TYPE,
                UnknownExtension(group_data.encode()?),
            ))?;
            Ok(GroupContextChanges {
                extensions: Some(extensions),
                components: Vec::new(),
            })
        }
    }

    /// APQ self-update on both the T and PQ groups.
    ///
    /// Produces a single combined commit via apqmls that forces a self-update of the key material
    /// in both groups. Return [`ApqGroupOperationParamsOut`] so the caller can persist it as
    /// `ApqOther` pending chat operation.
    async fn apq_update(
        &mut self,
        txn: &mut WriteDbTransaction<'_>,
        signer: LeafSigningKeyRef<'_>,
        new_group_data: Option<GroupData>,
        derivation_epoch: DerivationEpoch,
        own_client_reference: &QsReference,
    ) -> anyhow::Result<ApqGroupOperationParamsOut> {
        let aad = AadMessage::empty_group_operation().tls_serialize_detached()?;
        self.mls_group.set_aad(aad);

        let GroupContextChanges {
            extensions,
            components,
        } = self.group_context_changes(new_group_data)?;

        let own_client_reference = self.is_self_group().then_some(own_client_reference);
        let credential = match signer.as_self_group() {
            Some(signer) => self.unpublished_self_group_credential(signer)?,
            None => None,
        };
        let t_own_leaf_node = self.mls_group.own_leaf_node().context("No own leaf node")?;
        let t_leaf_node_parameters = Self::update_leaf_node_extensions(
            t_own_leaf_node.extensions(),
            self.own_leaf_capabilities(),
            own_client_reference,
            credential,
        )?;
        let pq_own_leaf_node = self
            .pq
            .as_ref()
            .context("No PQ group found")?
            .mls_group
            .own_leaf_node()
            .context("No own PQ leaf node")?;
        // The PQ leaf keeps its empty credential.
        let pq_leaf_node_parameters = Self::update_leaf_node_extensions(
            pq_own_leaf_node.extensions(),
            self.own_leaf_capabilities(),
            own_client_reference,
            None,
        )?;

        let vc_group_id = self.resolve_vc_emulation_group(&mut *txn).await?;

        let provider = AirOpenMlsProvider::new(txn.as_mut());
        let (t_mls_group, pq_mls_group) = self.apq_mls_groups_mut()?;
        let mut builder =
            apqmls::commit_builder::CommitBuilder::from_groups(t_mls_group, pq_mls_group)
                .force_self_update(true)
                .leaf_node_parameters(t_leaf_node_parameters, pq_leaf_node_parameters)
                .derivation_epoch(derivation_epoch.rotates())
                .create_group_info(true);
        if let Some(group_id) = vc_group_id {
            builder = builder.vc_emulation(group_id);
        }
        if let Some(extensions) = extensions {
            builder = builder.propose_t_group_context_extensions(extensions);
        }
        for component in components {
            builder = builder.update_t_app_data(component);
        }
        let bundle = builder.finalize(&provider, &signer, |_| true, |_| true)?;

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

    /// Capabilities for the own leaf when a commit sets explicit leaf node parameters.
    ///
    /// Self-group leaves must keep advertising the self-group credential type, see
    /// [`self_group_leaf_node_capabilities`].
    fn own_leaf_capabilities(&self) -> Capabilities {
        if self.is_self_group() {
            self_group_leaf_node_capabilities()
        } else {
            default_leaf_node_capabilities()
        }
    }

    /// The credential to publish on the own T leaf of the self group with the next commit.
    ///
    /// `signer` is the signing key of our leaf in the self group. Returns the credential
    /// corresponding to the signer if it doesn't match the one in our leaf. Returns `None` if the
    /// leaf already carries it.
    fn unpublished_self_group_credential(
        &self,
        signer: &SelfGroupSigningKey,
    ) -> Result<Option<CredentialWithKey>> {
        let own_leaf_node = self.mls_group.own_leaf_node().context("No own leaf node")?;
        let credential = signer.credential().to_credential()?;
        if own_leaf_node.credential() == &credential {
            return Ok(None);
        }
        Ok(Some(CredentialWithKey {
            credential,
            signature_key: own_leaf_node.signature_key().clone(),
        }))
    }

    /// Leaf node parameters for a self-group commit that publish the `signer`'s credential, see
    /// [`Self::unpublished_self_group_credential`].
    ///
    /// Returns the T and the PQ parameters, or `None` if the own leaf already carries the
    /// credential.
    pub(crate) fn self_group_leaf_node_parameters(
        &self,
        signer: &SelfGroupSigningKey,
    ) -> Result<Option<(LeafNodeParameters, LeafNodeParameters)>> {
        let Some(credential) = self.unpublished_self_group_credential(signer)? else {
            return Ok(None);
        };
        let t_leaf_node_parameters = LeafNodeParameters::builder()
            .with_credential_with_key(credential)
            .build();
        Ok(Some((
            t_leaf_node_parameters,
            LeafNodeParameters::builder().build(),
        )))
    }

    /// Builds the leaf node parameters for a self update of our own leaf.
    /// `leaf_node_extensions` must be the leaf's current extensions.
    fn update_leaf_node_extensions(
        leaf_node_extensions: &Extensions<LeafNode>,
        capabilities: Capabilities,
        client_reference: Option<&QsReference>,
        credential: Option<CredentialWithKey>,
    ) -> anyhow::Result<LeafNodeParameters> {
        let mut extensions = leaf_node_extensions.clone();

        // Refresh the app data to what this version of the client advertises. Only touch the
        // leaf node extensions if something actually changed.
        let refreshed = leaf_node_extensions.app_data_dictionary().map(|current| {
            let mut dict = current.dictionary().clone();
            ClientAppData::refresh(&mut dict);
            (&dict != current.dictionary()).then_some(dict)
        });
        match refreshed {
            // Up to date
            Some(None) => {}
            Some(Some(dict)) => {
                extensions.add_or_replace(Extension::AppDataDictionary(
                    AppDataDictionaryExtension::new(dict),
                ))?;
            }
            None => {
                // App data extension is not present, add it with default values
                extensions.add(ClientAppData::current().to_extension())?;
            }
        }

        // Self groups created by older clients have no client reference on the
        // creator leaf. Also, clients before 0.23 could drop it during an APQ
        // self-update. We add it back so that every leaf of the self group
        // contains one.
        if let Some(client_reference) = client_reference
            && extensions
                .unknown(QS_CLIENT_REFERENCE_EXTENSION_TYPE)
                .is_none()
        {
            extensions.add(client_reference_extension(client_reference)?)?;
        }

        let mut leaf_node_parameters =
            LeafNodeParameters::builder().with_capabilities(capabilities);
        if &extensions != leaf_node_extensions {
            leaf_node_parameters = leaf_node_parameters.with_extensions(extensions);
        }
        if let Some(credential) = credential {
            leaf_node_parameters = leaf_node_parameters.with_credential_with_key(credential);
        }
        Ok(leaf_node_parameters.build())
    }
}

#[derive(Default)]
struct GroupContextChanges {
    extensions: Option<Extensions<GroupContext>>,
    components: Vec<ComponentData>,
}

pub(crate) fn client_reference_extension(
    client_reference: &QsReference,
) -> Result<Extension, tls_codec::Error> {
    // TODO: don't use Extension::Unknown
    Ok(Extension::Unknown(
        QS_CLIENT_REFERENCE_EXTENSION_TYPE,
        UnknownExtension(client_reference.tls_serialize_detached()?),
    ))
}

#[cfg(test)]
mod tests {
    use aircommon::mls_group_config::{
        QS_CLIENT_REFERENCE_EXTENSION_TYPE, default_leaf_node_capabilities,
        self_group_leaf_node_capabilities,
    };
    use airprotos::client::{app_data::ClientAppData, component::AirFeatures};
    use openmls::prelude::{
        AppDataDictionary, AppDataDictionaryExtension, Extension, Extensions, LeafNode,
    };

    use super::client_reference_extension;
    use crate::{groups::Group, utils::random_client_reference};

    fn extensions_with_dict(dict: AppDataDictionary) -> Extensions<LeafNode> {
        Extensions::from_vec(vec![Extension::AppDataDictionary(
            AppDataDictionaryExtension::new(dict),
        )])
        .expect("valid extensions")
    }

    /// No app data dictionary -> add the current one
    #[test]
    fn no_app_data_dictionary() {
        let extensions = Extensions::empty();
        let params = Group::update_leaf_node_extensions(
            &extensions,
            default_leaf_node_capabilities(),
            None,
            None,
        )
        .unwrap();
        assert_eq!(
            params.extensions(),
            Some(&ClientAppData::current().leaf_node_extensions())
        );
    }

    /// Empty app data dictionary -> filled with the current one
    #[test]
    fn empty_app_data_dictionary() {
        let extensions = extensions_with_dict(AppDataDictionary::new());
        let params = Group::update_leaf_node_extensions(
            &extensions,
            default_leaf_node_capabilities(),
            None,
            None,
        )
        .unwrap();
        assert_eq!(
            params.extensions(),
            Some(&ClientAppData::current().leaf_node_extensions())
        );
    }

    #[test]
    fn stale_app_data_is_refreshed() {
        let stale = ClientAppData {
            features: AirFeatures::default(),
            virtual_client: false,
        };
        let extensions = stale.leaf_node_extensions();
        let params = Group::update_leaf_node_extensions(
            &extensions,
            default_leaf_node_capabilities(),
            None,
            None,
        )
        .unwrap();
        assert_eq!(
            params.extensions(),
            Some(&ClientAppData::current().leaf_node_extensions())
        );
    }

    /// Up-to-date app data -> extensions in params are unchanged (None)
    #[test]
    fn up_to_date_app_data_is_left_alone() {
        let extensions = ClientAppData::current().leaf_node_extensions();
        let params = Group::update_leaf_node_extensions(
            &extensions,
            default_leaf_node_capabilities(),
            None,
            None,
        )
        .unwrap();
        assert!(params.extensions().is_none());
    }

    #[test]
    fn missing_client_reference_is_added() {
        let extensions = ClientAppData::current().leaf_node_extensions();
        let client_reference = random_client_reference();
        let params = Group::update_leaf_node_extensions(
            &extensions,
            self_group_leaf_node_capabilities(),
            Some(&client_reference),
            None,
        )
        .unwrap();

        let mut expected = extensions.clone();
        expected
            .add(client_reference_extension(&client_reference).unwrap())
            .unwrap();
        assert_eq!(params.extensions(), Some(&expected));
    }

    #[test]
    fn existing_client_reference_is_kept() {
        let mut extensions = ClientAppData::current().leaf_node_extensions();
        extensions
            .add(client_reference_extension(&random_client_reference()).unwrap())
            .unwrap();
        let params = Group::update_leaf_node_extensions(
            &extensions,
            self_group_leaf_node_capabilities(),
            Some(&random_client_reference()),
            None,
        )
        .unwrap();
        assert!(params.extensions().is_none());
    }

    #[test]
    fn client_reference_is_added_alongside_refreshed_app_data() {
        let extensions = Extensions::empty();
        let client_reference = random_client_reference();
        let params = Group::update_leaf_node_extensions(
            &extensions,
            self_group_leaf_node_capabilities(),
            Some(&client_reference),
            None,
        )
        .unwrap();

        let extensions = params.extensions().expect("extensions changed");
        assert!(extensions.app_data_dictionary().is_some());
        assert!(
            extensions
                .unknown(QS_CLIENT_REFERENCE_EXTENSION_TYPE)
                .is_some()
        );
    }
}
