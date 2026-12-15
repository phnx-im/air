// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Typed views of Air's MLS app data dictionary.
//!
//! There are four layers:
//!
//! 1. Component bodies: bytes under an id. Live in `component.rs`.
//! 2. The dictionary: `AppDataDictionary`, a map from id to bytes, plus the meta entries
//!    `AppComponents` and `SafeAad`. This is what the types below model.
//! 3. The extension: `Extension::AppDataDictionary(AppDataDictionaryExtension)`, one entry in an
//!    extensions list. Wrapper around the second layer.
//! 4. The extension list: `Extensions<LeafNode>`, `Extensions<KeyPackage>`,
//!    `Extensions<GroupContext>`. Holds the third layer next to unrelated things: the QS client
//!    reference in leaves, required capabilities and group data extension in the group context.

use std::iter;

use aircommon::codec;
use mls_assist::components::ComponentsList;
use openmls::{
    component::{ComponentData, ComponentId, ComponentType},
    components::vc_derivation_info::VC_COMPONENT_ID,
    group::GroupContext,
    prelude::{
        AppDataDictionary, AppDataDictionaryExtension, Extension, Extensions, KeyPackage, LeafNode,
    },
};
use tls_codec::{DeserializeBytes, Serialize};
use tracing::error;

use crate::client::{
    component::{
        AIR_COMPONENT_ID, AIR_GROUP_PROFILE_COMPONENT_ID, AirComponent, AirFeatures, GroupTombstone,
    },
    group::GroupProfileComponent,
};

/// List of components supported by this client.
const SUPPORTED_COMPONENTS: &[ComponentId] = &[AIR_COMPONENT_ID, AIR_GROUP_PROFILE_COMPONENT_ID];

/// App data a client advertises in its leaf node or key package.
///
/// Typed view of the app data dictionary in those places. The group context has its own view, see
/// [`GroupAppData`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClientAppData {
    /// Features of the client operating the leaf.
    pub features: AirFeatures,
    /// The leaf is operated by a virtual client.
    ///
    /// Read from the `AppComponents` entry, see `VC_COMPONENT_ID`.
    pub virtual_client: bool,
}

/// App data describing a group, stored in its group context.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GroupAppData {
    /// Fixed at creation.
    pub is_self_group: bool,
    /// Components whose SafeAAD is required.
    ///
    /// None if the group does not use SafeAAD.
    pub safe_aad_components: Option<Vec<ComponentId>>,
    /// Group profile component.
    ///
    /// Missing for legacy groups where the group profile is stored in a group context extension.
    pub profile: Option<GroupProfileComponent>,
    /// See [`AirComponent::tombstone`].
    pub tombstone: Option<GroupTombstone>,
}

impl ClientAppData {
    /// What this version of the client advertises.
    pub fn current() -> Self {
        Self {
            features: AirFeatures::default_leaf_or_key_package_features(),
            virtual_client: false,
        }
    }

    pub fn current_for(virtual_client: bool) -> Self {
        Self {
            virtual_client,
            ..Self::current()
        }
    }

    // Layer 2: the dictionary

    /// `None` if the dictionary carries no Air component.
    fn from_dictionary(dict: &AppDataDictionary) -> Option<Self> {
        let component = air_component(dict)?;
        Some(Self {
            features: component.features,
            virtual_client: is_virtual_client(dict),
        })
    }

    /// Refreshes the client app data in an existing leaf dictionary to what this version of the
    /// client advertises.
    ///
    /// Only the Air component and the list of app component ids are touched. The former is
    /// replaced. The latter only gets ids added, never removed, so ids owned by other components
    /// and the virtual client marker survive.
    pub fn refresh(dict: &mut AppDataDictionary) {
        Self {
            virtual_client: is_virtual_client(dict),
            ..Self::current()
        }
        .write_into(dict);
    }

    /// Same as [`Self::refresh`], but advertises `features` instead of the current ones.
    pub fn refresh_features(dict: &mut AppDataDictionary, features: AirFeatures) {
        Self {
            features,
            virtual_client: is_virtual_client(dict),
        }
        .write_into(dict);
    }

    fn write_into(&self, dict: &mut AppDataDictionary) {
        let app_component_ids = ComponentType::AppComponents.into();
        let mut component_ids = components_list(dict, app_component_ids)
            .map(|list| list.component_ids)
            .unwrap_or_default();
        let wanted = SUPPORTED_COMPONENTS
            .iter()
            .copied()
            .chain(self.virtual_client.then_some(VC_COMPONENT_ID));
        for id in wanted {
            if !component_ids.contains(&id) {
                component_ids.push(id);
            }
        }
        insert_components_list(dict, app_component_ids, component_ids);
        insert_air_component(
            dict,
            &AirComponent {
                features: self.features.clone(),
                // In a leaf node or a key package, these fields have no meaning
                // => they must be unset.
                is_self_group: false,
                tombstone: None,
            },
        );
    }

    fn to_dictionary(&self) -> AppDataDictionary {
        let mut dict = AppDataDictionary::new();
        self.write_into(&mut dict);
        dict
    }

    // Layer 3 and 4: extension and extensions list.

    pub fn from_leaf(leaf: &LeafNode) -> Option<Self> {
        Self::from_leaf_extensions(leaf.extensions())
    }

    fn from_leaf_extensions(extensions: &Extensions<LeafNode>) -> Option<Self> {
        Self::from_dictionary(extensions.app_data_dictionary()?.dictionary())
    }

    /// Whether the leaf is operated by a virtual client.
    ///
    /// Only looks at the `AppComponents` entry, so it also works for leaves
    /// without a decodable Air component.
    pub fn leaf_is_virtual_client(leaf: &LeafNode) -> bool {
        leaf.extensions()
            .app_data_dictionary()
            .is_some_and(|extension| is_virtual_client(extension.dictionary()))
    }

    pub fn to_extension(&self) -> Extension {
        Extension::AppDataDictionary(AppDataDictionaryExtension::new(self.to_dictionary()))
    }

    pub fn leaf_node_extensions(&self) -> Extensions<LeafNode> {
        Extensions::from_vec(vec![self.to_extension()]).expect("invalid extensions")
    }

    pub fn key_package_extensions(&self) -> Extensions<KeyPackage> {
        Extensions::from_vec(vec![self.to_extension()]).expect("invalid extensions")
    }
}

impl GroupAppData {
    // Layer 2: the dictionary

    fn from_dictionary(dict: &AppDataDictionary) -> Option<Self> {
        let component = air_component(dict)?;
        let safe_aad_components =
            components_list(dict, ComponentType::SafeAad.into()).map(|list| list.component_ids);
        let profile = dict.get(&AIR_GROUP_PROFILE_COMPONENT_ID).and_then(|data| {
            GroupProfileComponent::from_bytes(data)
                .inspect_err(|error| {
                    error!(%error, "Failed to deserialize group profile component");
                })
                .ok()
        });
        Some(Self {
            is_self_group: component.is_self_group,
            safe_aad_components,
            profile,
            tombstone: component.tombstone,
        })
    }

    fn component_ids(&self) -> impl Iterator<Item = ComponentId> {
        [
            Some(AIR_COMPONENT_ID),
            self.safe_aad_components
                .is_some()
                .then_some(ComponentType::SafeAad.into()),
            self.profile
                .is_some()
                .then_some(AIR_GROUP_PROFILE_COMPONENT_ID),
        ]
        .into_iter()
        .flatten()
    }

    /// Writes into `dict`, adding to the `AppComponents` list and never removing from it.
    fn write_into(&self, dict: &mut AppDataDictionary) -> Result<(), codec::Error> {
        let app_components = ComponentType::AppComponents.into();
        let mut component_ids = components_list(dict, app_components)
            .map(|list| list.component_ids)
            .unwrap_or_default();
        let wanted = self.component_ids();
        for id in wanted {
            if !component_ids.contains(&id) {
                component_ids.push(id);
            }
        }
        insert_components_list(dict, app_components, component_ids);

        if let Some(ids) = &self.safe_aad_components {
            insert_components_list(dict, ComponentType::SafeAad.into(), ids.clone());
        }
        if let Some(profile) = &self.profile {
            dict.insert(AIR_GROUP_PROFILE_COMPONENT_ID, profile.to_bytes()?);
        }
        insert_air_component(
            dict,
            &AirComponent {
                features: AirFeatures::default_leaf_or_key_package_features(),
                is_self_group: self.is_self_group,
                tombstone: self.tombstone.clone(),
            },
        );
        Ok(())
    }

    fn to_dictionary(&self) -> Result<AppDataDictionary, codec::Error> {
        let mut dict = AppDataDictionary::new();
        self.write_into(&mut dict)?;
        Ok(dict)
    }

    /// Returns a list of components that differ from those in `extensions`.
    ///
    /// Only the components this type writes are compared: the `AppComponents` list, the Air
    /// component, SafeAad and the profile.
    pub fn to_components(
        &self,
        extensions: &Extensions<GroupContext>,
    ) -> Result<Vec<ComponentData>, codec::Error> {
        let current = extensions
            .app_data_dictionary()
            .map(|extension| extension.dictionary());

        let mut dict = AppDataDictionary::new();
        // Re-seed app components to keep foreign ids
        if let Some(data) = current.and_then(|cur| cur.get(&ComponentType::AppComponents.into())) {
            dict.insert(ComponentType::AppComponents.into(), data.to_vec());
        }
        self.write_into(&mut dict)?;
        let owned = iter::once(ComponentType::AppComponents.into()).chain(self.component_ids());
        Ok(owned
            .filter_map(|id| {
                let data = dict.remove(&id)?; // takes ownership of bytes
                let changed = current.and_then(|cur| cur.get(&id)) != Some(data.as_slice());
                changed.then(|| ComponentData::from_parts(id, data))
            })
            .collect())
    }

    // Layer 3 and 4: extension and extensions list.

    pub fn from_group_context(extensions: &Extensions<GroupContext>) -> Option<Self> {
        Self::from_dictionary(extensions.app_data_dictionary()?.dictionary())
    }

    pub fn is_self_group_context(extensions: &Extensions<GroupContext>) -> bool {
        Self::from_group_context(extensions).is_some_and(|data| data.is_self_group)
    }

    /// The Air component of the group context, as stored.
    pub fn air_component(extensions: &Extensions<GroupContext>) -> Option<AirComponent> {
        air_component(extensions.app_data_dictionary()?.dictionary())
    }

    /// Whether the group context carries a tombstone, whatever its context.
    pub fn has_tombstone(extensions: &Extensions<GroupContext>) -> bool {
        Self::from_group_context(extensions).is_some_and(|data| data.tombstone.is_some())
    }

    /// The tombstone of the group context, if any.
    pub fn tombstone(extensions: &Extensions<GroupContext>) -> Option<GroupTombstone> {
        Self::from_group_context(extensions).and_then(|data| data.tombstone)
    }

    pub fn group_profile(extensions: &Extensions<GroupContext>) -> Option<GroupProfileComponent> {
        Self::from_group_context(extensions).and_then(|data| data.profile)
    }

    pub fn to_extension(&self) -> Result<Extension, codec::Error> {
        Ok(Extension::AppDataDictionary(
            AppDataDictionaryExtension::new(self.to_dictionary()?),
        ))
    }
}

pub trait GroupAppDataExt {
    fn has_group_profile_component(&self) -> bool;
}

impl GroupAppDataExt for Extensions<GroupContext> {
    fn has_group_profile_component(&self) -> bool {
        self.app_data_dictionary()
            .is_some_and(|ext| ext.dictionary().contains(&AIR_GROUP_PROFILE_COMPONENT_ID))
    }
}

/// Returns the components list for the given component id.
///
/// Note that both components `AppComponents` and `SafeAad` are stored in the app data as a
/// components list.
fn components_list(dict: &AppDataDictionary, id: ComponentId) -> Option<ComponentsList> {
    let data = dict.get(&id)?;
    ComponentsList::tls_deserialize_exact_bytes(data)
        .inspect_err(|error| error!(%error, "Failed to deserialize components list"))
        .ok()
}

fn insert_components_list(
    dict: &mut AppDataDictionary,
    id: ComponentId,
    component_ids: Vec<ComponentId>,
) {
    dict.insert(
        id,
        ComponentsList { component_ids }
            .tls_serialize_detached()
            .expect("invalid components list"),
    );
}

fn air_component(dict: &AppDataDictionary) -> Option<AirComponent> {
    let data = dict.get(&AIR_COMPONENT_ID)?;
    AirComponent::from_bytes(data)
        .inspect_err(|error| error!(%error, "Failed to deserialize Air component"))
        .ok()
}

fn insert_air_component(dict: &mut AppDataDictionary, component: &AirComponent) {
    dict.insert(
        AIR_COMPONENT_ID,
        component.to_bytes().expect("invalid Air component"),
    );
}

fn is_virtual_client(dict: &AppDataDictionary) -> bool {
    components_list(dict, ComponentType::AppComponents.into())
        .is_some_and(|list| list.component_ids.contains(&VC_COMPONENT_ID))
}

#[cfg(test)]
mod test {
    use aircommon::{codec::PersistenceCodec, time::TimeStamp};
    use mimi_content::content_container::{EncryptionAlgorithm, HashAlgorithm};
    use uuid::uuid;

    use crate::client::{
        component::TombstoneContext,
        group::{EncryptedGroupTitle, ExternalGroupProfile},
    };

    use super::*;

    fn dictionary_of(extension: Extension) -> AppDataDictionary {
        let Extension::AppDataDictionary(extension) = extension else {
            panic!("not an app data dictionary extension");
        };
        extension.dictionary().clone()
    }

    fn app_components(dict: &AppDataDictionary) -> Vec<ComponentId> {
        components_list(dict, ComponentType::AppComponents.into())
            .unwrap()
            .component_ids
    }

    fn test_profile() -> GroupProfileComponent {
        GroupProfileComponent {
            encrypted_title: Some(EncryptedGroupTitle {
                ciphertext: b"title-ciphertext".to_vec(),
                nonce: [0xAA; _],
                aad: b"group-title".to_vec(),
            }),
            external_group_profile: Some(ExternalGroupProfile {
                object_id: uuid!("89fea7df-3823-4688-8915-00ab38db1577"),
                size: 42,
                enc_alg: Some(EncryptionAlgorithm::Aes256Gcm),
                nonce: [0xBB; _],
                aad: b"group-profile".to_vec(),
                hash_alg: HashAlgorithm::Sha256,
                content_hash: [0xCC; 32].to_vec(),
            }),
        }
    }

    #[test]
    fn default_extensions_are_valid() {
        // Checks that the functions below never panic
        let _ = ClientAppData::current().to_extension();
        let _ = ClientAppData::current().leaf_node_extensions();
        let _ = ClientAppData::current().key_package_extensions();
        let _ = ClientAppData::current_for(true).leaf_node_extensions();
    }

    /// Default extensions can be extended but must be backwards compatible.
    #[test]
    fn default_extensions_stability() {
        let leaf_node_extensions = ClientAppData::current().leaf_node_extensions();
        let key_package_extensions = ClientAppData::current().key_package_extensions();
        for (a, b) in leaf_node_extensions
            .iter()
            .zip(key_package_extensions.iter())
        {
            assert_eq!(a, b);
        }

        let bytes = PersistenceCodec::to_vec(&leaf_node_extensions).unwrap();
        let diag = cbor_diag::parse_bytes(&bytes[1..]).unwrap().to_hex();
        insta::assert_snapshot!(diag);
    }

    #[test]
    fn client_app_data_round_trip() {
        let data = ClientAppData::current_for(true);
        let dict = data.to_dictionary();
        assert_eq!(ClientAppData::from_dictionary(&dict), Some(data));

        let leaf = ClientAppData::current().leaf_node_extensions();
        assert_eq!(
            ClientAppData::from_leaf_extensions(&leaf),
            Some(ClientAppData::current())
        );
        assert_eq!(
            ClientAppData::from_leaf_extensions(&Extensions::<LeafNode>::empty()),
            None
        );
    }

    #[test]
    fn refresh_keeps_virtual_client_marker_and_foreign_entries() {
        const FOREIGN_COMPONENT_ID: ComponentId = 0x8043;
        let mut dict = ClientAppData {
            features: AirFeatures::default(),
            virtual_client: true,
        }
        .to_dictionary();
        dict.insert(FOREIGN_COMPONENT_ID, b"foreign".to_vec());

        ClientAppData::refresh(&mut dict);

        let data = ClientAppData::from_dictionary(&dict).unwrap();
        assert!(data.virtual_client);
        assert_eq!(
            data.features,
            AirFeatures::default_leaf_or_key_package_features()
        );
        assert_eq!(
            dict.get(&FOREIGN_COMPONENT_ID).unwrap(),
            b"foreign".to_vec()
        );
    }

    #[test]
    fn refresh_adds_missing_air_component() {
        let mut dict = AppDataDictionary::new();
        assert_eq!(ClientAppData::from_dictionary(&dict), None);

        ClientAppData::refresh(&mut dict);
        assert_eq!(
            ClientAppData::from_dictionary(&dict),
            Some(ClientAppData::current())
        );
    }

    #[test]
    fn self_group_flag_is_read_from_group_context_extensions() {
        let group_context_extensions = |is_self_group| {
            Extensions::from_vec(vec![
                GroupAppData {
                    is_self_group,
                    safe_aad_components: None,
                    profile: None,
                    tombstone: None,
                }
                .to_extension()
                .unwrap(),
            ])
            .unwrap()
        };

        assert!(GroupAppData::is_self_group_context(
            &group_context_extensions(true)
        ));
        assert!(!GroupAppData::is_self_group_context(
            &group_context_extensions(false)
        ));

        // A missing component counts as not a self-group.
        assert!(!GroupAppData::is_self_group_context(&Extensions::empty()));
    }

    #[test]
    fn group_app_data_round_trip() {
        for data in [
            GroupAppData {
                is_self_group: true,
                safe_aad_components: Some(vec![0x8042]),
                profile: Some(test_profile()),
                tombstone: None,
            },
            GroupAppData {
                is_self_group: false,
                safe_aad_components: None,
                profile: None,
                tombstone: None,
            },
            GroupAppData {
                is_self_group: false,
                safe_aad_components: None,
                profile: None,
                tombstone: Some(GroupTombstone::deleted(TimeStamp::now())),
            },
        ] {
            let extensions = Extensions::from_vec(vec![data.to_extension().unwrap()]).unwrap();
            assert_eq!(GroupAppData::from_group_context(&extensions), Some(data));
        }
    }

    #[test]
    fn tombstone_is_read_from_group_context_extensions() {
        let group_context_extensions = |tombstone| {
            Extensions::from_vec(vec![
                GroupAppData {
                    is_self_group: false,
                    safe_aad_components: None,
                    profile: None,
                    tombstone,
                }
                .to_extension()
                .unwrap(),
            ])
            .unwrap()
        };

        let deleted = GroupTombstone::deleted(TimeStamp::now());
        let extensions = group_context_extensions(Some(deleted.clone()));
        assert!(GroupAppData::has_tombstone(&extensions));
        assert_eq!(GroupAppData::tombstone(&extensions), Some(deleted));

        let unknown = GroupTombstone {
            timestamp: None,
            context: TombstoneContext::Unknown,
        };
        assert!(GroupAppData::has_tombstone(&group_context_extensions(
            Some(unknown)
        )));

        assert!(!GroupAppData::has_tombstone(&group_context_extensions(
            None
        )));
        assert!(!GroupAppData::has_tombstone(&Extensions::empty()));
    }

    #[test]
    fn group_profile_component_stability() {
        let bytes = test_profile().to_bytes().unwrap();
        let diag = cbor_diag::parse_bytes(&bytes[1..]).unwrap().to_hex();
        insta::assert_snapshot!(diag);
    }

    #[test]
    fn group_profile_is_carried_only_when_set() {
        let dict = dictionary_of(
            GroupAppData {
                is_self_group: false,
                safe_aad_components: None,
                profile: Some(test_profile()),
                tombstone: None,
            }
            .to_extension()
            .unwrap(),
        );
        assert!(dict.contains(&AIR_GROUP_PROFILE_COMPONENT_ID));
        assert!(app_components(&dict).contains(&AIR_GROUP_PROFILE_COMPONENT_ID));

        let dict = dictionary_of(
            GroupAppData {
                is_self_group: false,
                safe_aad_components: None,
                profile: None,
                tombstone: None,
            }
            .to_extension()
            .unwrap(),
        );
        assert!(!dict.contains(&AIR_GROUP_PROFILE_COMPONENT_ID));
        assert!(!app_components(&dict).contains(&AIR_GROUP_PROFILE_COMPONENT_ID));
    }

    #[test]
    fn components_match_extension() {
        let data = GroupAppData {
            is_self_group: true,
            safe_aad_components: Some(vec![VC_COMPONENT_ID]),
            profile: Some(test_profile()),
            tombstone: Some(GroupTombstone::deleted(TimeStamp::now())),
        };

        let mut dict = AppDataDictionary::new();
        for component in data.to_components(&Extensions::empty()).unwrap() {
            dict.insert(component.id(), component.data().to_vec());
        }

        assert_eq!(dict, dictionary_of(data.to_extension().unwrap()));
    }

    #[test]
    fn unchanged_app_data_yields_no_components() {
        let data = GroupAppData {
            is_self_group: true,
            safe_aad_components: Some(vec![VC_COMPONENT_ID]),
            profile: Some(test_profile()),
            tombstone: Some(GroupTombstone::deleted(TimeStamp::now())),
        };
        let extensions = Extensions::from_vec(vec![data.to_extension().unwrap()]).unwrap();

        assert!(data.to_components(&extensions).unwrap().is_empty());
    }

    #[test]
    fn components_keep_foreign_components() {
        const FOREIGN_COMPONENT_ID: ComponentId = 0x0006;
        let app_components_id: ComponentId = ComponentType::AppComponents.into();
        let mut dict = AppDataDictionary::new();
        insert_components_list(
            &mut dict,
            app_components_id,
            vec![AIR_COMPONENT_ID, FOREIGN_COMPONENT_ID],
        );
        insert_air_component(&mut dict, &AirComponent::default());
        dict.insert(FOREIGN_COMPONENT_ID, b"foreign".to_vec());
        let extensions = Extensions::from_vec(vec![Extension::AppDataDictionary(
            AppDataDictionaryExtension::new(dict.clone()),
        )])
        .unwrap();

        let data = GroupAppData {
            is_self_group: false,
            safe_aad_components: None,
            profile: Some(test_profile()),
            tombstone: None,
        };
        let components = data.to_components(&extensions).unwrap();
        assert!(
            components
                .iter()
                .all(|component| component.id() != FOREIGN_COMPONENT_ID)
        );

        for component in components {
            dict.insert(component.id(), component.data().to_vec());
        }
        let ids = components_list(&dict, app_components_id)
            .unwrap()
            .component_ids;
        assert_eq!(
            ids,
            [
                AIR_COMPONENT_ID,
                FOREIGN_COMPONENT_ID,
                AIR_GROUP_PROFILE_COMPONENT_ID
            ]
        );
        assert_eq!(dict.get(&FOREIGN_COMPONENT_ID), Some(&b"foreign"[..]));
        assert_eq!(GroupAppData::from_dictionary(&dict), Some(data));
    }

    /// An undecodable profile component reads as no profile, so callers fall back to the legacy
    /// group data extension instead of failing.
    #[test]
    fn undecodable_group_profile_reads_as_none() {
        let mut dict = GroupAppData {
            is_self_group: false,
            safe_aad_components: None,
            profile: Some(test_profile()),
            tombstone: None,
        }
        .to_dictionary()
        .unwrap();
        dict.insert(AIR_GROUP_PROFILE_COMPONENT_ID, b"garbage".to_vec());

        let data = GroupAppData::from_dictionary(&dict).unwrap();
        assert_eq!(data.profile, None);
    }

    /// `safe_aad_required()` on the group context checks for a dictionary entry whose *key* is the
    /// SafeAad component id. This pins that the helper puts the marker in the right place: a wrong
    /// placement compiles and runs, but silently disables the entire SafeAAD pipeline.
    #[test]
    fn group_context_dictionary_with_safe_aad() {
        const REQUIRED_SAFE_AAD_COMPONENT_ID: ComponentId = 0x8042;
        let dict = dictionary_of(
            GroupAppData {
                is_self_group: false,
                safe_aad_components: Some(vec![REQUIRED_SAFE_AAD_COMPONENT_ID]),
                profile: None,
                tombstone: None,
            }
            .to_extension()
            .unwrap(),
        );

        // The SafeAad entry is present as a dictionary key...
        let safe_aad_id = ComponentId::from(ComponentType::SafeAad);
        assert!(dict.contains(&safe_aad_id));

        // ...and its value parses as a `ComponentsList` carrying the given ids
        // (`safe_aad_required_components()` errors on unparsable values).
        let value = dict.get(&safe_aad_id).unwrap();
        let list: ComponentsList = tls_codec::Deserialize::tls_deserialize_exact(value).unwrap();
        assert_eq!(list.component_ids, vec![REQUIRED_SAFE_AAD_COMPONENT_ID]);

        // The AppComponents entry is present and parseable, too, and advertises the embedded
        // component.
        let value = dict
            .get(&ComponentId::from(ComponentType::AppComponents))
            .unwrap();
        let list: ComponentsList = tls_codec::Deserialize::tls_deserialize_exact(value).unwrap();
        assert!(list.component_ids.contains(&AIR_COMPONENT_ID));

        // The component itself is embedded in the dictionary.
        assert!(dict.contains(&AIR_COMPONENT_ID));
    }

    #[test]
    fn group_context_dictionary_without_safe_aad() {
        let dict = dictionary_of(
            GroupAppData {
                is_self_group: false,
                safe_aad_components: None,
                profile: None,
                tombstone: None,
            }
            .to_extension()
            .unwrap(),
        );

        assert!(!dict.contains(&ComponentId::from(ComponentType::SafeAad)));

        let value = dict
            .get(&ComponentId::from(ComponentType::AppComponents))
            .unwrap();
        let list: ComponentsList = tls_codec::Deserialize::tls_deserialize_exact(value).unwrap();
        assert_eq!(list.component_ids, vec![AIR_COMPONENT_ID]);
    }

    /// Ids owned by other components (e.g. APQ) share the list with Air's. Refreshing must not
    /// drop them.
    #[test]
    fn refresh_keeps_foreign_component_ids() {
        const FOREIGN_COMPONENT_ID: ComponentId = 0x8043;
        let app_components_id: ComponentId = ComponentType::AppComponents.into();
        let mut dict = AppDataDictionary::new();
        insert_components_list(
            &mut dict,
            app_components_id,
            vec![FOREIGN_COMPONENT_ID, AIR_COMPONENT_ID],
        );
        insert_air_component(&mut dict, &AirComponent::default());
        ClientAppData::refresh(&mut dict);
        let ids = components_list(&dict, app_components_id)
            .unwrap()
            .component_ids;
        assert!(ids.contains(&FOREIGN_COMPONENT_ID));
        assert!(ids.contains(&AIR_COMPONENT_ID));

        // Already complete -> nothing changes
        let before = dict.clone();
        ClientAppData::refresh(&mut dict);
        assert_eq!(dict, before);
    }
}
