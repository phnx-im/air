// SPDX-FileCopyrightText: 2025 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

use aircommon::{
    credentials::{self, keys},
    crypto::{
        aead::{self, AEAD_KEY_SIZE},
        secrets,
        signatures::private_keys::SIGNATURE_PUBLIC_KEY_SIZE,
    },
    identifiers,
    messages::{
        client_ds, client_ds_out::AddUsersInfoOut, client_references, welcome_attribution_info,
    },
};
use apqmls::messages::{ApqMlsMessageIn, ApqMlsMessageOut};
use mls_assist::messages::AssistedWelcome;
use openmls::prelude::{MlsMessageBodyIn, MlsMessageIn, group_info};

use crate::{
    convert::{ConvertError, Required, TlsProto, bytes_proto, tls_proto},
    delivery_service::v1::{
        ApqAddUsersInfo, ApqMlsMessage, TargetedApplicationMessage,
        targeted_message_payload::TargetedMessageType,
    },
    validation::{InvalidFieldLength, MissingFieldExt},
};

use super::v1::{
    AddUsersInfo, AssistedMessage, ClientVerifyingKey, EncryptedUserProfileKey,
    EncryptedWelcomeAttributionInfo, GroupEpoch, GroupInfo, GroupStateEarKey, LeafNodeIndex,
    MlsMessage, QsReference, RatchetTree, RoomState, SealedClientReference,
    SealedClientReferencesSignature, UserCredential,
};

bytes_proto!(
    ClientVerifyingKey =
        keys::ClientVerifyingKey("client verifying key", SIGNATURE_PUBLIC_KEY_SIZE),
);

tls_proto!(
    AssistedMessage = (
        mls_assist::messages::AssistedMessageOut,
        mls_assist::messages::AssistedMessageIn
    ),
    MlsMessage = (openmls::framing::MlsMessageOut, MlsMessageIn),
    ApqMlsMessage = (ApqMlsMessageOut, ApqMlsMessageIn),
    GroupInfo = (group_info::GroupInfo, group_info::VerifiableGroupInfo),
    RatchetTree = (
        openmls::treesync::RatchetTree,
        openmls::treesync::RatchetTreeIn
    ),
    RoomState = (mimi_room_policy::RoomState, mimi_room_policy::RoomState),
    UserCredential = (
        credentials::UserCredential,
        credentials::VerifiableUserCredential
    ),
);

impl From<identifiers::SealedClientReference> for SealedClientReference {
    fn from(value: identifiers::SealedClientReference) -> Self {
        Self {
            ciphertext: Some(value.into_ciphertext().into()),
        }
    }
}

impl TryFrom<SealedClientReference> for identifiers::SealedClientReference {
    type Error = ConvertError;

    fn try_from(proto: SealedClientReference) -> Result<Self, Self::Error> {
        let ciphertext: openmls::prelude::HpkeCiphertext =
            proto.ciphertext.required("ciphertext")?;
        Ok(ciphertext.into())
    }
}

impl From<client_references::SealedClientReferencesSignature> for SealedClientReferencesSignature {
    fn from(value: client_references::SealedClientReferencesSignature) -> Self {
        Self {
            ciphertext: Some(value.into_ciphertext().into()),
        }
    }
}

impl TryFrom<SealedClientReferencesSignature>
    for client_references::SealedClientReferencesSignature
{
    type Error = ConvertError;

    fn try_from(proto: SealedClientReferencesSignature) -> Result<Self, Self::Error> {
        let ciphertext: openmls::prelude::HpkeCiphertext =
            proto.ciphertext.required("ciphertext")?;
        Ok(ciphertext.into())
    }
}

impl From<identifiers::QsReference> for QsReference {
    fn from(value: identifiers::QsReference) -> Self {
        Self {
            client_homeserver_domain: Some(value.client_homeserver_domain.into()),
            sealed_reference: Some(value.sealed_reference.into()),
        }
    }
}

impl TryFrom<QsReference> for identifiers::QsReference {
    type Error = ConvertError;

    fn try_from(proto: QsReference) -> Result<Self, Self::Error> {
        Ok(Self {
            client_homeserver_domain: proto
                .client_homeserver_domain
                .as_ref()
                .required("client_homeserver_domain")?,
            sealed_reference: proto.sealed_reference.required("sealed_reference")?,
        })
    }
}

impl From<aead::keys::EncryptedUserProfileKey> for EncryptedUserProfileKey {
    fn from(value: aead::keys::EncryptedUserProfileKey) -> Self {
        Self {
            ciphertext: Some(value.into()),
        }
    }
}

impl TryFrom<EncryptedUserProfileKey> for aead::keys::EncryptedUserProfileKey {
    type Error = ConvertError;

    fn try_from(proto: EncryptedUserProfileKey) -> Result<Self, Self::Error> {
        proto.ciphertext.required("ciphertext")
    }
}

impl From<Vec<u8>> for MlsMessage {
    fn from(value: Vec<u8>) -> Self {
        Self { tls: value }
    }
}

impl From<&aead::keys::GroupStateEarKey> for GroupStateEarKey {
    fn from(value: &aead::keys::GroupStateEarKey) -> Self {
        Self {
            key: value.as_ref().secret().to_vec(),
        }
    }
}

impl TryFrom<&GroupStateEarKey> for aead::keys::GroupStateEarKey {
    type Error = InvalidFieldLength;

    fn try_from(proto: &GroupStateEarKey) -> Result<Self, Self::Error> {
        let bytes: [u8; AEAD_KEY_SIZE] =
            InvalidFieldLength::array("group state EAR key", &proto.key)?;
        Ok(secrets::Secret::from(bytes).into())
    }
}

impl From<GroupEpoch> for openmls::group::GroupEpoch {
    fn from(epoch: GroupEpoch) -> Self {
        epoch.value.into()
    }
}

impl From<openmls::group::GroupEpoch> for GroupEpoch {
    fn from(epoch: openmls::group::GroupEpoch) -> Self {
        Self {
            value: epoch.as_u64(),
        }
    }
}

impl From<LeafNodeIndex> for openmls::prelude::LeafNodeIndex {
    fn from(leaf_node_index: LeafNodeIndex) -> Self {
        Self::new(leaf_node_index.index)
    }
}

impl From<openmls::prelude::LeafNodeIndex> for LeafNodeIndex {
    fn from(leaf_node_index: openmls::prelude::LeafNodeIndex) -> Self {
        Self {
            index: leaf_node_index.u32(),
        }
    }
}

impl From<welcome_attribution_info::EncryptedWelcomeAttributionInfo>
    for EncryptedWelcomeAttributionInfo
{
    fn from(value: welcome_attribution_info::EncryptedWelcomeAttributionInfo) -> Self {
        Self {
            ciphertext: Some(value.into()),
        }
    }
}

impl TryFrom<EncryptedWelcomeAttributionInfo>
    for welcome_attribution_info::EncryptedWelcomeAttributionInfo
{
    type Error = ConvertError;

    fn try_from(proto: EncryptedWelcomeAttributionInfo) -> Result<Self, Self::Error> {
        proto.ciphertext.required("ciphertext")
    }
}

impl TryFrom<AddUsersInfoOut> for AddUsersInfo {
    type Error = tls_codec::Error;

    fn try_from(value: AddUsersInfoOut) -> Result<Self, Self::Error> {
        Ok(Self {
            welcome: Some(MlsMessage::encode_tls(&value.welcome)?),
            encrypted_welcome_attribution_info: value
                .encrypted_welcome_attribution_infos
                .into_iter()
                .map(From::from)
                .collect(),
        })
    }
}

impl TryFrom<AddUsersInfo> for client_ds::AddUsersInfo {
    type Error = ConvertError;

    fn try_from(proto: AddUsersInfo) -> Result<Self, Self::Error> {
        let message: MlsMessageIn = proto
            .welcome
            .ok_or_missing_field("welcome")?
            .decode_tls()
            .map_err(ConvertError::InvalidTls)?;
        let MlsMessageBodyIn::Welcome(welcome) = message.extract() else {
            return Err(ConvertError::InvalidWelcome);
        };
        let welcome = AssistedWelcome { welcome };
        Ok(Self {
            welcome,
            encrypted_welcome_attribution_infos: proto
                .encrypted_welcome_attribution_info
                .into_iter()
                .map(TryFrom::try_from)
                .collect::<Result<Vec<_>, _>>()?,
        })
    }
}

impl TryFrom<ApqAddUsersInfo> for client_ds::ApqAddUsersInfo {
    type Error = ConvertError;

    fn try_from(proto: ApqAddUsersInfo) -> Result<Self, Self::Error> {
        let message: ApqMlsMessageIn = proto
            .welcome
            .ok_or_missing_field("welcome")?
            .decode_tls()
            .map_err(ConvertError::InvalidTls)?;
        let Some(welcome) = message.into_welcome() else {
            return Err(ConvertError::InvalidWelcome);
        };
        Ok(Self {
            welcome,
            encrypted_welcome_attribution_infos: proto
                .encrypted_welcome_attribution_info
                .into_iter()
                .map(TryFrom::try_from)
                .collect::<Result<Vec<_>, _>>()?,
        })
    }
}

impl TryFrom<&aircommon::messages::client_ds_out::TargetedMessageType> for TargetedMessageType {
    type Error = tls_codec::Error;

    fn try_from(
        value: &aircommon::messages::client_ds_out::TargetedMessageType,
    ) -> Result<Self, Self::Error> {
        match value {
            aircommon::messages::client_ds_out::TargetedMessageType::ApplicationMessage {
                message,
                recipient,
            } => Ok(TargetedMessageType::ApplicationMessage(
                TargetedApplicationMessage {
                    message: Some(AssistedMessage::encode_tls(message)?),
                    recipient: Some((*recipient).into()),
                },
            )),
        }
    }
}
