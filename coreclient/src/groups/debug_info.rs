// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Debug info for groups.

use std::collections::HashMap;

use aircommon::{
    credentials::LeafCredential,
    identifiers::{QualifiedGroupId, UserId},
    mls_group_config::{
        FRIENDSHIP_PACKAGE_PROPOSAL_TYPE, GROUP_DATA_EXTENSION_TYPE,
        QS_CLIENT_REFERENCE_EXTENSION_TYPE, SUPPORTED_PROTOCOL_VERSIONS,
    },
};
use airprotos::client::app_data::GroupAppData;
use airprotos::client::component::{
    AIR_COMPONENT_ID, AIR_GROUP_PROFILE_COMPONENT_ID, AirComponent, AirFeatures, GroupTombstone,
};
use airprotos::client::group::{EncryptedGroupTitle, ExternalGroupProfile, GroupData};
use anyhow::Context as _;
use hex::ToHex as _;
use mls_assist::components::ComponentsList;
use openmls::{
    component::ComponentType,
    extensions::AppDataDictionary,
    group::GroupId,
    prelude::{Ciphersuite, ExtensionType, ProposalType, RequiredCapabilitiesExtension},
};
use tls_codec::DeserializeBytes as _;

use crate::{
    ChatId, UserProfile,
    chats::GroupDataExt,
    clients::CoreUser,
    db::access::ReadConnection,
    groups::{Group, openmls_provider::KeyRefWrapper},
    outbound_service::resync::{Resync, ResyncDebugInfo},
};

impl CoreUser {
    /// Returns debug info for a group
    pub async fn chat_debug_info(&self, chat_id: ChatId) -> anyhow::Result<GroupDebugInfo> {
        let mut connection = self.db().read().await?;
        let group = Group::load_with_chat_id(&mut connection, chat_id)
            .await?
            .context("Group not found")?;
        GroupDebugInfo::from_group(connection, &group).await
    }
}

#[derive(Debug, Clone)]
pub struct GroupDebugInfo {
    pub group_id: String,
    pub epoch: u64,
    pub ciphersuite: String,
    pub versions: Vec<String>,
    pub own_leaf_index: u32,
    pub self_updated_at: Option<String>,
    pub pending_proposals: usize,
    pub has_pending_commit: bool,
    pub required_capabilities: Option<RequiredDebugCapabilities>,
    pub members: HashMap<u32, DebugCapabilities>,
    pub group_data: Option<GroupDataDebugInfo>,
    /// App data of the T group context.
    pub app_data: Option<AppDataDebugInfo>,
    pub size_bytes: u64,
    pub pq: Option<PqGroupDebugInfo>,
    pub resync: Option<ResyncDebugInfo>,
}

#[derive(Debug, Clone)]
pub struct PqGroupDebugInfo {
    pub group_id: String,
    pub epoch: u64,
    pub ciphersuite: String,
    pub self_updated_at: Option<String>,
    pub pending_proposals: usize,
    pub has_pending_commit: bool,
    pub size_bytes: u64,
}

#[derive(Debug, Clone)]
pub struct GroupDataDebugInfo {
    pub encrypted_title: Option<EncryptedGroupTitleDebugInfo>,
    pub external_group_profile: Option<ExternalGroupProfileDebugInfo>,
}

#[derive(Debug, Clone)]
pub struct EncryptedGroupTitleDebugInfo {
    pub ciphertext: String,
    pub nonce: String,
    pub aad: String,
}

#[derive(Debug, Clone)]
pub struct ExternalGroupProfileDebugInfo {
    pub object_id: String,
    pub size: u64,
    pub enc_alg: Option<String>,
    pub aad: String,
    pub nonce: String,
    pub hash_alg: String,
    pub content_hash: String,
}

#[derive(Debug, Clone)]
pub struct RequiredDebugCapabilities {
    pub extension_types: Vec<String>,
    pub proposal_types: Vec<String>,
    pub credential_types: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct AppDataDebugInfo {
    pub components: Vec<String>,
    pub air_component: Option<AirComponentDebugInfo>,
    /// Only set in the group context.
    pub group_profile: Option<GroupDataDebugInfo>,
}

/// An [`AirComponent`] with the tombstone rendered as a string.
#[derive(Debug, Clone)]
pub struct AirComponentDebugInfo {
    pub features: AirFeatures,
    pub is_self_group: bool,
    pub tombstone: Option<String>,
}

impl From<AirComponent> for AirComponentDebugInfo {
    fn from(component: AirComponent) -> Self {
        Self {
            features: component.features,
            is_self_group: component.is_self_group,
            tombstone: component
                .tombstone
                .map(|GroupTombstone { timestamp, context }| {
                    let timestamp = timestamp.map_or_else(
                        || "no timestamp".to_owned(),
                        |timestamp| timestamp.to_rfc3339(),
                    );
                    format!("{context:?} at {timestamp}")
                }),
        }
    }
}

#[derive(Debug, Clone)]
pub struct DebugCapabilities {
    pub user_id: String,
    pub display_name: String,
    pub versions: Vec<String>,
    pub ciphersuites: Vec<String>,
    pub extensions: Vec<String>,
    pub proposals: Vec<String>,
    pub app_data: Option<AppDataDebugInfo>,
}

impl GroupDebugInfo {
    async fn from_group(
        mut connection: impl ReadConnection,
        group: &Group,
    ) -> anyhow::Result<Self> {
        let group_id = QualifiedGroupId::try_from(group.group_id())?.to_string();
        let epoch = group.mls_group().epoch().as_u64();
        let ciphersuite = group.mls_group().ciphersuite().to_string();
        let versions = SUPPORTED_PROTOCOL_VERSIONS
            .iter()
            .map(|v| v.to_string())
            .collect();
        let own_leaf_index = group.mls_group().own_leaf_index().u32();
        let self_updated_at = group.self_updated_at.map(|dt| dt.to_rfc3339());
        let pending_proposals = group.mls_group().pending_proposals().count();
        let has_pending_commit = group.mls_group().pending_commit().is_some();
        let required_capabilities = group
            .mls_group()
            .extensions()
            .required_capabilities()
            .map(RequiredDebugCapabilities::from_extension);
        let group_data = group
            .mls_group()
            .extensions()
            .unknown(GROUP_DATA_EXTENSION_TYPE)
            .and_then(|ext| GroupData::decode(&ext.0).ok())
            .map(GroupDataDebugInfo::from);
        let app_data = group
            .mls_group()
            .extensions()
            .app_data_dictionary()
            .map(|ext| {
                let mut app_data = AppDataDebugInfo::from_app_data_dictionary(ext.dictionary());
                app_data.group_profile =
                    GroupAppData::group_profile(group.mls_group().extensions())
                        .map(|profile| GroupData::from(profile).into());
                app_data
            });

        let mut members = HashMap::new();
        for member in group.mls_group().members() {
            let credential = LeafCredential::from_credential(&member.credential)?;
            let leaf_node = group
                .mls_group()
                .public_group()
                .leaf(member.index)
                .context("No leaf node for member")?;
            let user_id = credential.user_id(group.own_user_id());
            let user_profile = UserProfile::load(&mut connection, user_id).await;
            members.insert(
                member.index.u32(),
                DebugCapabilities::from_leaf_node(user_id, user_profile, leaf_node),
            );
        }

        let size_bytes = group_data_size_bytes(&mut connection, group.group_id()).await?;

        let resync = Resync::debug_info(&mut connection, group.group_id()).await?;

        let pq = if let Some(pq) = group.pq.as_ref() {
            let pq_group_id = QualifiedGroupId::try_from(pq.mls_group.group_id())?.to_string();
            let pq_size_bytes =
                group_data_size_bytes(&mut connection, pq.mls_group.group_id()).await?;
            Some(PqGroupDebugInfo {
                group_id: pq_group_id,
                epoch: pq.mls_group.epoch().as_u64(),
                ciphersuite: pq.mls_group.ciphersuite().to_string(),
                self_updated_at: pq.self_updated_at.map(|dt| dt.to_rfc3339()),
                pending_proposals: pq.mls_group.pending_proposals().count(),
                has_pending_commit: pq.mls_group.pending_commit().is_some(),
                size_bytes: pq_size_bytes,
            })
        } else {
            None
        };

        Ok(Self {
            group_id,
            epoch,
            ciphersuite,
            versions,
            own_leaf_index,
            self_updated_at,
            pending_proposals,
            has_pending_commit,
            required_capabilities,
            members,
            group_data,
            app_data,
            size_bytes,
            pq,
            resync,
        })
    }
}

async fn group_data_size_bytes(
    mut connection: impl ReadConnection,
    group_id: &GroupId,
) -> sqlx::Result<u64> {
    let total: Option<i64> =
        sqlx::query_scalar("SELECT SUM(LENGTH(group_data)) FROM group_data WHERE group_id = ?")
            .bind(KeyRefWrapper(group_id))
            .fetch_one(connection.as_mut())
            .await?;
    Ok(total.unwrap_or(0).max(0) as u64)
}

impl RequiredDebugCapabilities {
    fn from_extension(extension: &RequiredCapabilitiesExtension) -> Self {
        Self {
            extension_types: extension
                .extension_types()
                .iter()
                .map(format_extension_type)
                .collect(),
            proposal_types: extension
                .proposal_types()
                .iter()
                .map(format_proposal_type)
                .collect(),
            credential_types: extension
                .credential_types()
                .iter()
                .map(|t| format!("{t:?}"))
                .collect(),
        }
    }
}

impl DebugCapabilities {
    fn from_leaf_node(
        user_id: &UserId,
        user_profile: UserProfile,
        leaf_node: &openmls::prelude::LeafNode,
    ) -> Self {
        let capabilities = leaf_node.capabilities();
        let app_data = leaf_node
            .extensions()
            .app_data_dictionary()
            .map(|ext| AppDataDebugInfo::from_app_data_dictionary(ext.dictionary()));
        Self {
            user_id: format!("{user_id:?}"),
            display_name: user_profile.display_name.to_string(),
            versions: capabilities
                .versions()
                .iter()
                .map(|v| v.to_string())
                .collect(),
            ciphersuites: capabilities
                .ciphersuites()
                .iter()
                .map(|c| {
                    Ciphersuite::try_from(*c)
                        .map(|c| c.to_string())
                        .unwrap_or_else(|_| "unknown".into())
                })
                .collect(),
            extensions: capabilities
                .extensions()
                .iter()
                .map(format_extension_type)
                .collect(),
            proposals: capabilities
                .proposals()
                .iter()
                .map(format_proposal_type)
                .collect(),
            app_data,
        }
    }
}

impl AppDataDebugInfo {
    fn from_app_data_dictionary(dict: &AppDataDictionary) -> Self {
        let components = dict
            .get(&ComponentType::AppComponents.into())
            .and_then(|data| ComponentsList::tls_deserialize_exact_bytes(data).ok())
            .map(|list| {
                list.component_ids
                    .iter()
                    .map(|id| match *id {
                        AIR_COMPONENT_ID => format!("Air({id:#06x})"),
                        AIR_GROUP_PROFILE_COMPONENT_ID => format!("GroupProfile({id:#06x})"),
                        _ => format!("{id:#06x}"),
                    })
                    .collect()
            })
            .unwrap_or_default();
        let air_component = dict
            .get(&AIR_COMPONENT_ID)
            .and_then(|data| AirComponent::from_bytes(data).ok())
            .map(From::from);
        Self {
            components,
            air_component,
            group_profile: None,
        }
    }
}

fn format_extension_type(t: &ExtensionType) -> String {
    match t {
        ExtensionType::Unknown(QS_CLIENT_REFERENCE_EXTENSION_TYPE) => {
            format!("QsClientReference({QS_CLIENT_REFERENCE_EXTENSION_TYPE:#06x})")
        }
        ExtensionType::Unknown(GROUP_DATA_EXTENSION_TYPE) => {
            format!("GroupData({GROUP_DATA_EXTENSION_TYPE:#06x})")
        }
        ExtensionType::Unknown(n) => format!("Unknown({n:#06x})"),
        _ => format!("{t:?}"),
    }
}

fn format_proposal_type(t: &ProposalType) -> String {
    match t {
        ProposalType::Custom(FRIENDSHIP_PACKAGE_PROPOSAL_TYPE) => {
            format!("FriendshipPackage({FRIENDSHIP_PACKAGE_PROPOSAL_TYPE:#06x})")
        }
        ProposalType::Custom(n) => format!("Custom({n:#06x})"),
        _ => format!("{t:?}"),
    }
}

impl From<GroupData> for GroupDataDebugInfo {
    fn from(
        GroupData {
            encrypted_title,
            external_group_profile,
        }: GroupData,
    ) -> Self {
        Self {
            encrypted_title: encrypted_title.map(From::from),
            external_group_profile: external_group_profile.map(From::from),
        }
    }
}

impl From<EncryptedGroupTitle> for EncryptedGroupTitleDebugInfo {
    fn from(
        EncryptedGroupTitle {
            ciphertext,
            nonce,
            aad,
        }: EncryptedGroupTitle,
    ) -> Self {
        Self {
            ciphertext: ciphertext.encode_hex(),
            nonce: nonce.encode_hex(),
            aad: aad.encode_hex(),
        }
    }
}

impl From<ExternalGroupProfile> for ExternalGroupProfileDebugInfo {
    fn from(
        ExternalGroupProfile {
            object_id,
            size,
            enc_alg,
            nonce,
            aad,
            hash_alg,
            content_hash,
        }: ExternalGroupProfile,
    ) -> Self {
        Self {
            object_id: object_id.to_string(),
            size,
            enc_alg: enc_alg.map(|a| format!("{a:?}")),
            nonce: nonce.encode_hex(),
            aad: aad.encode_hex(),
            hash_alg: format!("{hash_alg:?}"),
            content_hash: content_hash.encode_hex(),
        }
    }
}
