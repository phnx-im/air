// SPDX-FileCopyrightText: 2025 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

use std::time::Duration;

use aircommon::{
    crypto::{
        self,
        hpke::HPKE_PUBLIC_KEY_SIZE,
        signatures::{self, private_keys::SIGNATURE_PUBLIC_KEY_SIZE},
    },
    identifiers,
    messages::{
        self, FRIENDSHIP_TOKEN_SIZE,
        push_token::{self, MAX_ENCRYPTED_PUSH_TOKEN_SIZE},
    },
};
use openmls::key_packages;
use tls_codec::{DeserializeBytes, Serialize};
use uuid::Uuid;

use crate::{
    convert::{ConvertError, Required, bytes_proto, tls_proto},
    queue_service::v1::ApqKeyPackage,
    validation::MissingFieldExt,
};

use super::v1::{
    ClientIdEncryptionKey, EncryptedPushToken, FriendshipToken, KeepAliveListenResponse,
    KeyPackage, ListenResponse, QsClientId, QsClientVerifyingKey, QsUserId, QsUserVerifyingKey,
    QueueMessage, listen_response,
};

impl From<identifiers::QsUserId> for QsUserId {
    fn from(value: identifiers::QsUserId) -> Self {
        let uuid = *value.as_uuid();
        Self {
            value: Some(uuid.into()),
        }
    }
}

impl TryFrom<QsUserId> for identifiers::QsUserId {
    type Error = ConvertError;

    fn try_from(proto: QsUserId) -> Result<Self, Self::Error> {
        let uuid: Uuid = proto.value.required("uuid")?;
        Ok(Self::from(uuid))
    }
}

impl From<identifiers::QsClientId> for QsClientId {
    fn from(value: identifiers::QsClientId) -> Self {
        let uuid = *value.as_uuid();
        Self {
            value: Some(uuid.into()),
        }
    }
}

impl TryFrom<QsClientId> for identifiers::QsClientId {
    type Error = ConvertError;

    fn try_from(proto: QsClientId) -> Result<Self, Self::Error> {
        let uuid: Uuid = proto.value.required("uuid")?;
        Ok(Self::from(uuid))
    }
}

impl TryFrom<EncryptedPushToken> for push_token::EncryptedPushToken {
    type Error = ConvertError;

    fn try_from(proto: EncryptedPushToken) -> Result<Self, Self::Error> {
        let ciphertext = proto.ciphertext.ok_or_missing_field("ciphertext")?;
        if ciphertext.ciphertext.len() > MAX_ENCRYPTED_PUSH_TOKEN_SIZE {
            return Err(ConvertError::TooLong {
                field: "encrypted push token",
                max: MAX_ENCRYPTED_PUSH_TOKEN_SIZE,
                actual: ciphertext.ciphertext.len(),
            });
        }
        ciphertext.try_into()
    }
}

impl From<push_token::EncryptedPushToken> for EncryptedPushToken {
    fn from(value: push_token::EncryptedPushToken) -> Self {
        Self {
            ciphertext: Some(value.into()),
        }
    }
}

bytes_proto!(
    QsUserVerifyingKey =
        signatures::keys::QsUserVerifyingKey("QS user verifying key", SIGNATURE_PUBLIC_KEY_SIZE),
    FriendshipToken = messages::FriendshipToken("friendship token", FRIENDSHIP_TOKEN_SIZE),
    QsClientVerifyingKey = signatures::keys::QsClientVerifyingKey(
        "QS client verifying key",
        SIGNATURE_PUBLIC_KEY_SIZE
    ),
    ClientIdEncryptionKey =
        crypto::hpke::ClientIdEncryptionKey("client ID encryption key", HPKE_PUBLIC_KEY_SIZE),
);

tls_proto!(KeyPackage = (key_packages::KeyPackage, key_packages::KeyPackageIn),);

impl TryFrom<&apqmls::messages::ApqKeyPackage> for ApqKeyPackage {
    type Error = tls_codec::Error;

    fn try_from(value: &apqmls::messages::ApqKeyPackage) -> Result<Self, Self::Error> {
        Ok(ApqKeyPackage {
            t_key_package_tls: value.t_key_package().tls_serialize_detached()?,
            pq_key_package_tls: value.pq_key_package().tls_serialize_detached()?,
        })
    }
}

impl TryFrom<&ApqKeyPackage> for apqmls::messages::ApqKeyPackageIn {
    type Error = tls_codec::Error;

    fn try_from(proto: &ApqKeyPackage) -> Result<Self, Self::Error> {
        Ok(apqmls::messages::ApqKeyPackageIn::new(
            DeserializeBytes::tls_deserialize_exact_bytes(&proto.t_key_package_tls)?,
            DeserializeBytes::tls_deserialize_exact_bytes(&proto.pq_key_package_tls)?,
        ))
    }
}

impl TryFrom<QueueMessage> for messages::QueueMessage {
    type Error = ConvertError;

    fn try_from(proto: QueueMessage) -> Result<Self, Self::Error> {
        Ok(Self {
            sequence_number: proto.sequence_number,
            ciphertext: proto.ciphertext.required("ciphertext")?,
        })
    }
}

impl From<messages::QueueMessage> for QueueMessage {
    fn from(value: messages::QueueMessage) -> Self {
        Self {
            sequence_number: value.sequence_number,
            ciphertext: Some(value.ciphertext.into()),
        }
    }
}

impl KeepAliveListenResponse {
    pub fn new(interval: Duration) -> Self {
        Self {
            interval_secs: interval.as_secs().try_into().unwrap_or(u32::MAX),
        }
    }
}

impl From<KeepAliveListenResponse> for ListenResponse {
    fn from(keep_alive: KeepAliveListenResponse) -> Self {
        Self {
            event: Some(listen_response::Event::KeepAlive(keep_alive)),
        }
    }
}

#[cfg(test)]
mod tests {
    use aircommon::crypto::{aead::AEAD_NONCE_SIZE, signatures::keys::QsUserSigningKey};

    use tonic::Status;

    use crate::common::v1::Ciphertext;

    use super::*;

    fn assert_exact_size<T, E>(size: usize, convert: impl Fn(Vec<u8>) -> Result<T, E>) {
        assert!(convert(vec![1; size]).is_ok());
        assert!(convert(vec![1; size - 1]).is_err());
        assert!(convert(vec![1; size + 1]).is_err());
        assert!(convert(Vec::new()).is_err());
    }

    #[test]
    fn qs_user_verifying_key_requires_exact_size() {
        assert_exact_size(SIGNATURE_PUBLIC_KEY_SIZE, |bytes| {
            signatures::keys::QsUserVerifyingKey::try_from(QsUserVerifyingKey { bytes })
        });
    }

    #[test]
    fn qs_client_verifying_key_requires_exact_size() {
        assert_exact_size(SIGNATURE_PUBLIC_KEY_SIZE, |bytes| {
            signatures::keys::QsClientVerifyingKey::try_from(QsClientVerifyingKey { bytes })
        });
    }

    #[test]
    fn client_id_encryption_key_requires_exact_size() {
        assert_exact_size(HPKE_PUBLIC_KEY_SIZE, |bytes| {
            crypto::hpke::ClientIdEncryptionKey::try_from(ClientIdEncryptionKey { bytes })
        });
    }

    #[test]
    fn friendship_token_requires_exact_size() {
        assert_exact_size(FRIENDSHIP_TOKEN_SIZE, |bytes| {
            messages::FriendshipToken::try_from(FriendshipToken { bytes })
        });
    }

    #[test]
    fn generated_values_pass_size_checks() {
        let signing_key = QsUserSigningKey::generate().unwrap();
        let bytes = signing_key.verifying_key().as_slice().to_vec();
        assert!(
            signatures::keys::QsUserVerifyingKey::try_from(QsUserVerifyingKey { bytes }).is_ok()
        );

        let token = messages::FriendshipToken::random().unwrap();
        assert!(messages::FriendshipToken::try_from(FriendshipToken::from(token)).is_ok());
    }

    fn encrypted_push_token(
        ciphertext_len: usize,
    ) -> Result<push_token::EncryptedPushToken, ConvertError> {
        EncryptedPushToken {
            ciphertext: Some(Ciphertext {
                ciphertext: vec![1; ciphertext_len],
                nonce: vec![2; AEAD_NONCE_SIZE],
            }),
        }
        .try_into()
    }

    #[test]
    fn encrypted_push_token_is_bounded() {
        assert!(encrypted_push_token(0).is_ok());
        assert!(encrypted_push_token(MAX_ENCRYPTED_PUSH_TOKEN_SIZE).is_ok());
        assert!(matches!(
            encrypted_push_token(MAX_ENCRYPTED_PUSH_TOKEN_SIZE + 1),
            Err(ConvertError::TooLong { actual, .. }) if actual == MAX_ENCRYPTED_PUSH_TOKEN_SIZE + 1
        ));
    }

    #[test]
    fn encrypted_push_token_still_checks_nonce() {
        let result = push_token::EncryptedPushToken::try_from(EncryptedPushToken {
            ciphertext: Some(Ciphertext {
                ciphertext: vec![1; 16],
                nonce: vec![2; AEAD_NONCE_SIZE - 1],
            }),
        });
        assert!(matches!(result, Err(ConvertError::InvalidLength(_))));
    }

    #[test]
    fn invalid_sizes_map_to_invalid_argument() {
        let error = signatures::keys::QsUserVerifyingKey::try_from(QsUserVerifyingKey {
            bytes: Vec::new(),
        })
        .unwrap_err();
        assert_eq!(Status::from(error).code(), tonic::Code::InvalidArgument);

        let error = encrypted_push_token(MAX_ENCRYPTED_PUSH_TOKEN_SIZE + 1).unwrap_err();
        assert_eq!(Status::from(error).code(), tonic::Code::InvalidArgument);
    }
}
