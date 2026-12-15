// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

use aircommon::mls_group_config::{GROUP_DATA_EXTENSION_TYPE, default_group_required_extensions};
use airprotos::client::{
    app_data::GroupAppData,
    group::{GroupData, GroupProfileComponent},
};
use anyhow::Context;
use openmls::{
    component::ComponentData,
    group::{GroupContext, MlsGroup},
    prelude::{
        Extension, ExtensionType, Extensions, LeafNodeIndex, Proposal, ProposalType,
        RequiredCapabilitiesExtension, StagedCommit,
    },
};
use tracing::warn;

use crate::{chats::GroupDataExt, groups::Group};

impl Group {
    pub(crate) fn group_data(&self) -> anyhow::Result<Option<GroupData>> {
        group_data_in(self.mls_group().extensions())
    }

    /// Group data changed by `staged_commit` if any.
    ///
    /// If the staged group context carries a group profile component, it is compared with the
    /// current group data, the component or else the legacy extension. So moving an unchanged
    /// profile from the legacy extension into the component is no change. Without a staged
    /// component, the legacy extension of a group context extensions proposal is returned.
    pub(super) fn group_data_from_staged_commit(
        &self,
        staged_commit: &StagedCommit,
    ) -> anyhow::Result<Option<GroupData>> {
        if let Some(staged) =
            GroupAppData::group_profile(staged_commit.group_context().extensions())
        {
            return Ok(changed_profile(self.mls_group().extensions(), staged));
        }

        // Fallback
        staged_commit
            .queued_proposals()
            .find_map(|p| {
                if let Proposal::GroupContextExtensions(extensions) = p.proposal()
                    && let Some(extension) =
                        extensions.extensions().unknown(GROUP_DATA_EXTENSION_TYPE)
                {
                    Some(GroupData::decode(&extension.0))
                } else {
                    None
                }
            })
            .transpose()
            .map_err(From::from)
    }

    pub(crate) fn needs_profile_migration(&self) -> bool {
        let extensions = self.mls_group().extensions();
        if extensions.unknown(GROUP_DATA_EXTENSION_TYPE).is_none() {
            return false;
        }
        if extensions.app_data_dictionary().is_some()
            && GroupAppData::from_group_context(extensions).is_none()
        {
            warn!(group_id =? self.group_id(), "Undecodable app data, not migrating group profile");
            return false;
        }
        if let Err(error) = group_data_in(extensions) {
            warn!(group_id =? self.group_id(), %error, "Undecodable group data, not migrating group profile");
            return false;
        }
        if let Some(leaf_index) = member_without_app_data(self.mls_group()) {
            warn!(
                group_id =? self.group_id(),
                %leaf_index,
                "Member without app data support, not migrating group profile"
            );
            return false;
        }
        true
    }

    pub(crate) fn prepare_profile_migration(
        &self,
        group_data: GroupData,
    ) -> anyhow::Result<ProfileMigration> {
        let current = self.mls_group.extensions();

        let mut app_data = match current.app_data_dictionary() {
            Some(_) => {
                GroupAppData::from_group_context(current).context("Invalid group app data")?
            }
            None => GroupAppData {
                is_self_group: false,
                safe_aad_components: None,
                profile: None,
                tombstone: None,
            },
        };
        // Move the profile, so members see no profile change.
        app_data.profile = Some(group_data.into_component());
        let components = app_data.to_components(current)?;

        let required_caps = migrated_required_capabilities(current.required_capabilities());
        let mut extensions = current.clone();
        extensions.remove(ExtensionType::Unknown(GROUP_DATA_EXTENSION_TYPE));
        extensions.add_or_replace(Extension::RequiredCapabilities(required_caps))?;

        Ok(ProfileMigration {
            extensions,
            components,
        })
    }
}

pub(crate) struct ProfileMigration {
    pub(crate) extensions: Extensions<GroupContext>,
    pub(crate) components: Vec<ComponentData>,
}

/// Group data in extension: the profile component, else the legacy extension.
fn group_data_in(extensions: &Extensions<GroupContext>) -> anyhow::Result<Option<GroupData>> {
    // First try to get the group data from the group profile component.
    if let Some(group_profile) = GroupAppData::group_profile(extensions) {
        return Ok(Some(group_profile.into()));
    }
    // Otherwise fall back to the group data extension.
    let Some(extension) = extensions.unknown(GROUP_DATA_EXTENSION_TYPE) else {
        return Ok(None);
    };
    Ok(Some(GroupData::decode(&extension.0)?))
}

/// The profile in `staged` if it differs from the group data in `current`.
fn changed_profile(
    current: &Extensions<GroupContext>,
    staged: GroupProfileComponent,
) -> Option<GroupData> {
    let staged = GroupData::from(staged);
    let current = group_data_in(current)
        .inspect_err(|error| warn!(%error, "Failed to decode current group data"))
        .ok()
        .flatten();
    (current.as_ref() != Some(&staged)).then_some(staged)
}

fn member_without_app_data(mls_group: &MlsGroup) -> Option<LeafNodeIndex> {
    let public_group = mls_group.public_group();
    mls_group
        .members()
        .map(|member| member.index)
        .find(|&index| {
            !public_group.leaf(index).is_some_and(|leaf| {
                let caps = leaf.capabilities();
                caps.extensions()
                    .contains(&ExtensionType::AppDataDictionary)
                    && caps.proposals().contains(&ProposalType::AppDataUpdate)
            })
        })
}

/// Required capabilities after the migration: app data added, legacy group data dropped.
fn migrated_required_capabilities(
    caps: Option<&RequiredCapabilitiesExtension>,
) -> RequiredCapabilitiesExtension {
    let caps = caps
        .cloned()
        .unwrap_or_else(default_group_required_extensions);
    let mut extension_types = caps.extension_types().to_vec();
    extension_types.retain(|t| *t != ExtensionType::Unknown(GROUP_DATA_EXTENSION_TYPE));
    if !extension_types.contains(&ExtensionType::AppDataDictionary) {
        extension_types.push(ExtensionType::AppDataDictionary);
    }
    let mut proposal_types = caps.proposal_types().to_vec();
    if !proposal_types.contains(&ProposalType::AppDataUpdate) {
        proposal_types.push(ProposalType::AppDataUpdate);
    }
    RequiredCapabilitiesExtension::new(&extension_types, &proposal_types, caps.credential_types())
}

#[cfg(test)]
mod tests {
    use aircommon::mls_group_config::{
        FRIENDSHIP_PACKAGE_PROPOSAL_TYPE, QS_CLIENT_REFERENCE_EXTENSION_TYPE,
    };
    use airprotos::client::group::EncryptedGroupTitle;
    use openmls::prelude::{CredentialType, Extension, UnknownExtension};

    use super::*;

    fn data(title: &[u8]) -> GroupData {
        GroupData {
            encrypted_title: Some(EncryptedGroupTitle {
                ciphertext: title.to_vec(),
                ..Default::default()
            }),
            external_group_profile: None,
        }
    }

    fn extensions(extension: Extension) -> Extensions<GroupContext> {
        Extensions::from_vec(vec![extension]).unwrap()
    }

    fn legacy(data: &GroupData) -> Extensions<GroupContext> {
        extensions(Extension::Unknown(
            GROUP_DATA_EXTENSION_TYPE,
            UnknownExtension(data.encode().unwrap()),
        ))
    }

    fn component(data: &GroupData) -> Extensions<GroupContext> {
        let app_data = GroupAppData {
            is_self_group: false,
            safe_aad_components: None,
            profile: Some(data.clone().into_component()),
            tombstone: None,
        };
        extensions(app_data.to_extension().unwrap())
    }

    #[test]
    fn changed_profile_cases() {
        let a = data(b"a");
        let b = data(b"b");
        let staged = |data: &GroupData| data.clone().into_component();

        // Migration of an unchanged profile
        assert_eq!(changed_profile(&legacy(&a), staged(&a)), None);
        // Migration together with a profile change
        assert_eq!(changed_profile(&legacy(&a), staged(&b)), Some(b.clone()));

        assert_eq!(changed_profile(&component(&a), staged(&a)), None);
        assert_eq!(changed_profile(&component(&a), staged(&b)), Some(b));

        assert_eq!(
            changed_profile(&Extensions::empty(), staged(&a)),
            Some(a.clone())
        );

        // Undecodable legacy extension counts as a change
        let garbage = extensions(Extension::Unknown(
            GROUP_DATA_EXTENSION_TYPE,
            UnknownExtension(b"garbage".to_vec()),
        ));
        assert_eq!(changed_profile(&garbage, staged(&a)), Some(a));
    }

    #[test]
    fn migrated_required_capabilities_of_pre_app_data_groups() {
        let credential_types = [CredentialType::Basic];
        let old = RequiredCapabilitiesExtension::new(
            &[
                ExtensionType::Unknown(QS_CLIENT_REFERENCE_EXTENSION_TYPE),
                ExtensionType::Unknown(GROUP_DATA_EXTENSION_TYPE),
                ExtensionType::LastResort,
            ],
            &[
                ProposalType::Custom(FRIENDSHIP_PACKAGE_PROPOSAL_TYPE),
                ProposalType::SelfRemove,
            ],
            &credential_types,
        );
        let expected = RequiredCapabilitiesExtension::new(
            &[
                ExtensionType::Unknown(QS_CLIENT_REFERENCE_EXTENSION_TYPE),
                ExtensionType::LastResort,
                ExtensionType::AppDataDictionary,
            ],
            &[
                ProposalType::Custom(FRIENDSHIP_PACKAGE_PROPOSAL_TYPE),
                ProposalType::SelfRemove,
                ProposalType::AppDataUpdate,
            ],
            &credential_types,
        );
        assert_eq!(migrated_required_capabilities(Some(&old)), expected);
    }

    #[test]
    fn migrated_required_capabilities_of_current_groups() {
        let current = default_group_required_extensions();
        assert_eq!(migrated_required_capabilities(Some(&current)), current);
        assert_eq!(migrated_required_capabilities(None), current);
    }
}
