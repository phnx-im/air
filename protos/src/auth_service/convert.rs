// SPDX-FileCopyrightText: 2025 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

use aircommon::{
    credentials::{self, keys},
    crypto::{
        self, Labeled, hash, hpke::HPKE_PUBLIC_KEY_SIZE,
        signatures::private_keys::SIGNATURE_PUBLIC_KEY_SIZE,
    },
    identifiers,
    messages::{
        self,
        client_as::{self},
    },
    registration,
};
use openmls::prelude::HpkeCiphertext;

use crate::{
    common::v1::{Signature, UserId},
    convert::{ConvertError, Required, bytes_proto},
    validation::{InvalidFieldLength, MissingFieldExt},
};

use super::v1::{
    AirProtocolVersion, AsCredential, AsCredentialBody, AsIntermediateCredential,
    AsIntermediateCredentialBody, AsIntermediateCredentialCsr, AsIntermediateCredentialPayload,
    AsIntermediateVerifyingKey, AsVerifyingKey, ChallengeType, ClientVerifyingKey,
    ConnectionEncryptionKey, ConnectionOfferMessage, ConnectionPackage, ConnectionPackagePayload,
    EncryptedUserProfile, Hash, SignatureScheme, UserCredential, UserCredentialCsr,
    UserCredentialPayload, UsernameHash, UsernameSignature, UsernameVerifyingKey,
};

bytes_proto!(
    ClientVerifyingKey =
        credentials::keys::ClientVerifyingKey("client verifying key", SIGNATURE_PUBLIC_KEY_SIZE),
    ConnectionEncryptionKey =
        crypto::ConnectionEncryptionKey("connection encryption key", HPKE_PUBLIC_KEY_SIZE),
    AsVerifyingKey =
        credentials::keys::AsVerifyingKey("AS verifying key", SIGNATURE_PUBLIC_KEY_SIZE),
    AsIntermediateVerifyingKey = credentials::keys::AsIntermediateVerifyingKey(
        "AS intermediate verifying key",
        SIGNATURE_PUBLIC_KEY_SIZE
    ),
    UsernameVerifyingKey =
        keys::UsernameVerifyingKey("username verifying key", SIGNATURE_PUBLIC_KEY_SIZE),
);

impl From<identifiers::UserId> for UserId {
    fn from(value: identifiers::UserId) -> Self {
        let (uuid, domain) = value.into_parts();
        Self {
            uuid: Some(uuid.into()),
            domain: Some(domain.into()),
        }
    }
}

impl TryFrom<UserId> for identifiers::UserId {
    type Error = ConvertError;

    fn try_from(proto: UserId) -> Result<Self, Self::Error> {
        Ok(Self::new(
            proto.uuid.required("uuid")?,
            proto.domain.as_ref().required("domain")?,
        ))
    }
}

impl From<credentials::UserCredentialCsr> for UserCredentialCsr {
    fn from(value: credentials::UserCredentialCsr) -> Self {
        Self {
            msl_version: value.version as u32,
            user_id: Some(value.user_id.into()),
            signature_scheme: value.signature_scheme as i32,
            verifying_key: Some(value.verifying_key.into()),
        }
    }
}

impl TryFrom<UserCredentialCsr> for credentials::UserCredentialCsr {
    type Error = ConvertError;

    fn try_from(proto: UserCredentialCsr) -> Result<Self, Self::Error> {
        let version = AirProtocolVersion {
            version: proto.msl_version,
        };
        let signature_scheme = parse_signature_scheme(proto.signature_scheme)?;

        Ok(Self {
            version: version.try_into()?,
            user_id: proto.user_id.required("user_id")?,
            signature_scheme,
            verifying_key: proto.verifying_key.required("verifying_key")?,
        })
    }
}

impl TryFrom<SignatureScheme> for openmls::prelude::SignatureScheme {
    type Error = ConvertError;

    fn try_from(value: SignatureScheme) -> Result<Self, Self::Error> {
        use openmls::prelude::SignatureScheme::*;
        match value {
            SignatureScheme::Unspecified => Err(ConvertError::UnsupportedSignatureScheme),
            SignatureScheme::EcdsaSecp256r1Sha256 => Ok(ECDSA_SECP256R1_SHA256),
            SignatureScheme::EcdsaSecp384r1Sha384 => Ok(ECDSA_SECP384R1_SHA384),
            SignatureScheme::EcdsaSecp521r1Sha512 => Ok(ECDSA_SECP521R1_SHA512),
            SignatureScheme::Ed25519 => Ok(ED25519),
            SignatureScheme::Ed448 => Ok(ED448),
            SignatureScheme::Mldsa44 => Ok(MLDSA44),
            SignatureScheme::Mldsa65 => Ok(MLDSA65),
            SignatureScheme::Mldsa87 => Ok(MLDSA87),
        }
    }
}

/// Parses the raw value of a signature scheme field.
///
/// Unknown values are rejected like an unspecified scheme.
fn parse_signature_scheme(value: i32) -> Result<openmls::prelude::SignatureScheme, ConvertError> {
    SignatureScheme::try_from(value)
        .unwrap_or_default()
        .try_into()
}

impl From<openmls::prelude::SignatureScheme> for SignatureScheme {
    fn from(value: openmls::prelude::SignatureScheme) -> Self {
        use openmls::prelude::SignatureScheme::*;
        match value {
            ECDSA_SECP256R1_SHA256 => SignatureScheme::EcdsaSecp256r1Sha256,
            ECDSA_SECP384R1_SHA384 => SignatureScheme::EcdsaSecp384r1Sha384,
            ECDSA_SECP521R1_SHA512 => SignatureScheme::EcdsaSecp521r1Sha512,
            ED25519 => SignatureScheme::Ed25519,
            ED448 => SignatureScheme::Ed448,
            MLDSA44 => SignatureScheme::Mldsa44,
            MLDSA65 => SignatureScheme::Mldsa65,
            MLDSA87 => SignatureScheme::Mldsa87,
        }
    }
}

impl From<messages::AirProtocolVersion> for AirProtocolVersion {
    fn from(value: messages::AirProtocolVersion) -> Self {
        Self {
            version: value as u32,
        }
    }
}

impl TryFrom<AirProtocolVersion> for messages::AirProtocolVersion {
    type Error = ConvertError;

    fn try_from(value: AirProtocolVersion) -> Result<Self, Self::Error> {
        match value.version {
            0 => Ok(messages::AirProtocolVersion::Alpha),
            _ => Err(ConvertError::UnsupportedVersion(value.version)),
        }
    }
}

impl<T: Labeled> From<hash::Hash<T>> for Hash {
    fn from(value: hash::Hash<T>) -> Self {
        Self {
            bytes: value.into_bytes().to_vec(),
        }
    }
}

impl<T: Labeled> TryFrom<Hash> for hash::Hash<T> {
    type Error = InvalidFieldLength;

    fn try_from(proto: Hash) -> Result<Self, Self::Error> {
        let hash_bytes = InvalidFieldLength::array("hash", &proto.bytes)?;
        Ok(hash::Hash::from_bytes(hash_bytes))
    }
}

impl TryFrom<UserCredential> for credentials::VerifiableUserCredential {
    type Error = ConvertError;

    fn try_from(proto: UserCredential) -> Result<Self, Self::Error> {
        let payload = proto.payload.required("payload")?;
        let signature = proto.signature.required("signature")?;
        Ok(Self::new(payload, signature))
    }
}

impl From<credentials::UserCredential> for UserCredential {
    fn from(value: credentials::UserCredential) -> Self {
        let (payload, signature) = value.into_parts();
        Self {
            payload: Some(payload.into()),
            signature: Some(signature.into()),
        }
    }
}

impl From<credentials::UserCredentialPayload> for UserCredentialPayload {
    fn from(value: credentials::UserCredentialPayload) -> Self {
        Self {
            csr: Some(value.csr.into()),
            expiration_data: Some(value.expiration_data.into()),
            credential_fingerprint: Some(value.signer_fingerprint.into()),
        }
    }
}

impl TryFrom<UserCredentialPayload> for credentials::UserCredentialPayload {
    type Error = ConvertError;

    fn try_from(proto: UserCredentialPayload) -> Result<Self, Self::Error> {
        let csr = proto.csr.required("csr")?;
        let expiration_data = proto.expiration_data.map(TryFrom::try_from).transpose()?;
        let signer_fingerprint = proto
            .credential_fingerprint
            .required("credential_fingerprint")?;
        Ok(credentials::UserCredentialPayload::new(
            csr,
            expiration_data,
            signer_fingerprint,
        ))
    }
}

impl From<messages::connection_package_v1::ConnectionPackageV1> for ConnectionPackage {
    fn from(value: messages::connection_package_v1::ConnectionPackageV1) -> Self {
        let (payload, signature) = value.into_parts();
        Self {
            payload: Some(payload.into()),
            signature: Some(signature.into()),
        }
    }
}

impl From<messages::connection_package::ConnectionPackage> for ConnectionPackage {
    fn from(value: messages::connection_package::ConnectionPackage) -> Self {
        let (payload, signature) = value.into_parts();
        Self {
            payload: Some(payload.into()),
            signature: Some(signature.into()),
        }
    }
}

impl From<messages::connection_package::ConnectionPackagePayload> for ConnectionPackagePayload {
    fn from(value: messages::connection_package::ConnectionPackagePayload) -> Self {
        Self {
            protocol_version: Some(value.protocol_version.into()),
            encryption_key: Some(value.encryption_key.into()),
            lifetime: Some(value.lifetime.into()),
            verifying_key: Some(value.verifying_key.into()),
            username_hash: Some(value.user_handle_hash.into()),
            is_last_resort: Some(value.is_last_resort.0),
        }
    }
}

impl From<messages::connection_package_v1::ConnectionPackageV1Payload>
    for ConnectionPackagePayload
{
    fn from(value: messages::connection_package_v1::ConnectionPackageV1Payload) -> Self {
        Self {
            protocol_version: Some(value.protocol_version.into()),
            encryption_key: Some(value.encryption_key.into()),
            lifetime: Some(value.lifetime.into()),
            verifying_key: Some(value.verifying_key.into()),
            username_hash: Some(value.user_handle_hash.into()),
            is_last_resort: None,
        }
    }
}

impl From<messages::connection_package::VersionedConnectionPackage> for ConnectionPackage {
    fn from(value: messages::connection_package::VersionedConnectionPackage) -> Self {
        match value {
            messages::connection_package::VersionedConnectionPackage::V1(cp_v1) => {
                ConnectionPackage::from(cp_v1)
            }
            messages::connection_package::VersionedConnectionPackage::V2(cp_v2) => {
                ConnectionPackage::from(cp_v2)
            }
        }
    }
}

impl TryFrom<ConnectionPackage> for messages::connection_package::VersionedConnectionPackageIn {
    type Error = ConvertError;

    fn try_from(proto: ConnectionPackage) -> Result<Self, Self::Error> {
        let payload: ConnectionPackagePayload = proto.payload.ok_or_missing_field("payload")?;
        let protocol_version = payload.protocol_version.required("protocol_version")?;
        let encryption_key = payload.encryption_key.required("encryption_key")?;
        let lifetime = payload.lifetime.required("lifetime")?;
        let verifying_key = payload.verifying_key.required("verifying_key")?;
        let user_handle_hash = payload.username_hash.required("username_hash")?;
        let is_last_resort = payload.is_last_resort.map(|b| b.into());
        let signature = proto.signature.required("signature")?;
        let result = if let Some(is_last_resort) = is_last_resort {
            let payload = messages::connection_package::ConnectionPackagePayload {
                protocol_version,
                encryption_key,
                lifetime,
                verifying_key,
                user_handle_hash,
                is_last_resort,
            };
            Self::V2(messages::connection_package::ConnectionPackageIn::new(
                payload, signature,
            ))
        } else {
            let payload = messages::connection_package_v1::ConnectionPackageV1Payload {
                protocol_version,
                encryption_key,
                lifetime,
                verifying_key,
                user_handle_hash,
            };
            Self::V1(messages::connection_package_v1::ConnectionPackageV1In::new(
                payload, signature,
            ))
        };
        Ok(result)
    }
}

impl From<messages::client_as_out::EncryptedUserProfile> for EncryptedUserProfile {
    fn from(value: messages::client_as_out::EncryptedUserProfile) -> Self {
        Self {
            ciphertext: Some(value.into()),
        }
    }
}

impl TryFrom<EncryptedUserProfile> for messages::client_as_out::EncryptedUserProfile {
    type Error = ConvertError;

    fn try_from(proto: EncryptedUserProfile) -> Result<Self, Self::Error> {
        proto.ciphertext.required("ciphertext")
    }
}

impl From<credentials::AsCredential> for AsCredential {
    fn from(value: credentials::AsCredential) -> Self {
        let (body, fingerprint) = value.into_parts();
        Self {
            body: Some(body.into()),
            fingerprint: Some(fingerprint.into()),
        }
    }
}

impl TryFrom<AsCredential> for credentials::AsCredential {
    type Error = ConvertError;

    fn try_from(proto: AsCredential) -> Result<Self, Self::Error> {
        Ok(Self::from_parts(
            proto.body.required("body")?,
            proto.fingerprint.required("fingerprint")?,
        ))
    }
}

impl From<credentials::AsCredentialBody> for AsCredentialBody {
    fn from(value: credentials::AsCredentialBody) -> Self {
        let signature_scheme: SignatureScheme = value.signature_scheme.into();
        Self {
            version: Some(value.version.into()),
            user_domain: Some(value.user_domain.into()),
            expiration_data: Some(value.expiration_data.into()),
            signature_scheme: signature_scheme.into(),
            verifying_key: Some(value.verifying_key.into()),
        }
    }
}

impl TryFrom<AsCredentialBody> for credentials::AsCredentialBody {
    type Error = ConvertError;

    fn try_from(proto: AsCredentialBody) -> Result<Self, Self::Error> {
        let signature_scheme = parse_signature_scheme(proto.signature_scheme)?;
        Ok(Self {
            version: proto.version.required("version")?,
            user_domain: proto.user_domain.as_ref().required("user_domain")?,
            expiration_data: proto.expiration_data.required("expiration_data")?,
            signature_scheme,
            verifying_key: proto.verifying_key.required("verifying_key")?,
        })
    }
}

impl From<credentials::AsIntermediateCredential> for AsIntermediateCredential {
    fn from(value: credentials::AsIntermediateCredential) -> Self {
        let (body, fingerprint) = value.into_parts();
        Self {
            body: Some(body.into()),
            fingerprint: Some(fingerprint.into()),
        }
    }
}

impl TryFrom<AsIntermediateCredential> for credentials::VerifiableAsIntermediateCredential {
    type Error = ConvertError;

    fn try_from(proto: AsIntermediateCredential) -> Result<Self, Self::Error> {
        let body = proto.body.ok_or_missing_field("body")?;
        Ok(Self::from_parts(
            body.credential.required("credential")?,
            body.signature.required("signature")?,
        ))
    }
}

impl From<credentials::AsIntermediateCredentialBody> for AsIntermediateCredentialBody {
    fn from(value: credentials::AsIntermediateCredentialBody) -> Self {
        let (credential, signature) = value.into_parts();
        Self {
            credential: Some(credential.into()),
            signature: Some(signature.into()),
        }
    }
}

impl From<credentials::AsIntermediateCredentialPayload> for AsIntermediateCredentialPayload {
    fn from(value: credentials::AsIntermediateCredentialPayload) -> Self {
        Self {
            csr: Some(value.csr.into()),
            expiration_data: Some(value.expiration_data.into()),
            signer_fingerprint: Some(value.signer_fingerprint.into()),
        }
    }
}

impl TryFrom<AsIntermediateCredentialPayload> for credentials::AsIntermediateCredentialPayload {
    type Error = ConvertError;

    fn try_from(proto: AsIntermediateCredentialPayload) -> Result<Self, Self::Error> {
        let csr = proto.csr.required("csr")?;
        let expiration_data = proto.expiration_data.required("expiration_data")?;
        let signer_fingerprint = proto.signer_fingerprint.required("signer_fingerprint")?;
        Ok(Self {
            csr,
            expiration_data,
            signer_fingerprint,
        })
    }
}

impl From<credentials::AsIntermediateCredentialCsr> for AsIntermediateCredentialCsr {
    fn from(value: credentials::AsIntermediateCredentialCsr) -> Self {
        Self {
            version: Some(value.version.into()),
            user_domain: Some(value.user_domain.into()),
            signature_scheme: SignatureScheme::from(value.signature_scheme).into(),
            verifying_key: Some(value.verifying_key.into()),
        }
    }
}

impl TryFrom<AsIntermediateCredentialCsr> for credentials::AsIntermediateCredentialCsr {
    type Error = ConvertError;

    fn try_from(proto: AsIntermediateCredentialCsr) -> Result<Self, Self::Error> {
        let version = proto.version.required("version")?;
        let signature_scheme = parse_signature_scheme(proto.signature_scheme)?;
        Ok(Self {
            version,
            user_domain: proto.user_domain.as_ref().required("user_domain")?,
            signature_scheme,
            verifying_key: proto.verifying_key.required("verifying_key")?,
        })
    }
}

impl From<client_as::ConnectionOfferMessage> for ConnectionOfferMessage {
    fn from(value: client_as::ConnectionOfferMessage) -> Self {
        let (ciphertext, connection_package_hash) = value.into_parts();
        let ciphertext: HpkeCiphertext = ciphertext.as_ref().clone();
        Self {
            ciphertext: Some(ciphertext.into()),
            connection_package_hash: Some(connection_package_hash.into()),
        }
    }
}

impl TryFrom<ConnectionOfferMessage> for client_as::ConnectionOfferMessage {
    type Error = ConvertError;

    fn try_from(proto: ConnectionOfferMessage) -> Result<Self, Self::Error> {
        let ciphertext: HpkeCiphertext = proto.ciphertext.required("ciphertext")?;
        let connection_package_hash = proto
            .connection_package_hash
            .required("connection_package_hash")?;
        Ok(Self::new(connection_package_hash, ciphertext.into()))
    }
}

impl TryFrom<UsernameHash> for identifiers::UsernameHash {
    type Error = InvalidFieldLength;

    fn try_from(proto: UsernameHash) -> Result<Self, Self::Error> {
        let hash = InvalidFieldLength::array("username hash", &proto.bytes)?;
        Ok(Self::new(hash))
    }
}

impl From<identifiers::UsernameHash> for UsernameHash {
    fn from(value: identifiers::UsernameHash) -> Self {
        Self {
            bytes: value.into_bytes().to_vec(),
        }
    }
}

impl From<keys::UsernameSignature> for UsernameSignature {
    fn from(value: keys::UsernameSignature) -> Self {
        Self {
            signature: Some(Signature {
                value: value.into_bytes(),
            }),
        }
    }
}

impl From<UsernameSignature> for keys::UsernameSignature {
    fn from(proto: UsernameSignature) -> Self {
        keys::UsernameSignature::from_bytes(proto.signature.unwrap_or_default().value)
    }
}

impl From<registration::ChallengeKind> for ChallengeType {
    fn from(kind: registration::ChallengeKind) -> Self {
        match kind {
            registration::ChallengeKind::InvitationCode => Self::InvitationCode,
            registration::ChallengeKind::AdmissionSession => Self::AdmissionSession,
        }
    }
}

impl ChallengeType {
    /// The kind this value names, or `None` for a kind this build does not
    /// know. A server may accept kinds a client has never heard of.
    pub fn known_kind(self) -> Option<registration::ChallengeKind> {
        match self {
            Self::InvitationCode => Some(registration::ChallengeKind::InvitationCode),
            Self::AdmissionSession => Some(registration::ChallengeKind::AdmissionSession),
            Self::Unspecified => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verifying_keys_require_exact_size() {
        for len in [
            0,
            SIGNATURE_PUBLIC_KEY_SIZE - 1,
            SIGNATURE_PUBLIC_KEY_SIZE + 1,
        ] {
            let bytes = vec![1; len];
            let proto = ClientVerifyingKey {
                bytes: bytes.clone(),
            };
            assert!(keys::ClientVerifyingKey::try_from(proto).is_err());
            let proto = AsVerifyingKey {
                bytes: bytes.clone(),
            };
            assert!(keys::AsVerifyingKey::try_from(proto).is_err());
            let proto = AsIntermediateVerifyingKey {
                bytes: bytes.clone(),
            };
            assert!(keys::AsIntermediateVerifyingKey::try_from(proto).is_err());
            let proto = UsernameVerifyingKey { bytes };
            assert!(keys::UsernameVerifyingKey::try_from(proto).is_err());
        }
        let bytes = vec![1; SIGNATURE_PUBLIC_KEY_SIZE];
        assert!(keys::UsernameVerifyingKey::try_from(UsernameVerifyingKey { bytes }).is_ok());
    }

    #[test]
    fn connection_encryption_key_requires_exact_size() {
        let convert =
            |bytes| crypto::ConnectionEncryptionKey::try_from(ConnectionEncryptionKey { bytes });
        assert!(convert(vec![1; HPKE_PUBLIC_KEY_SIZE]).is_ok());
        assert!(convert(vec![1; HPKE_PUBLIC_KEY_SIZE - 1]).is_err());
        assert!(convert(vec![1; HPKE_PUBLIC_KEY_SIZE + 1]).is_err());
        assert!(convert(Vec::new()).is_err());
    }
}
