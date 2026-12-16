// SPDX-FileCopyrightText: 2023 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

use mls_assist::{
    openmls::prelude::OpenMlsRand, openmls_rust_crypto::OpenMlsRustCrypto,
    openmls_traits::OpenMlsProvider,
};
use std::fmt;

use serde::{Deserialize, Serialize};
use subtle::ConstantTimeEq;
use tls_codec::{TlsDeserializeBytes, TlsSerialize, TlsSize};
use zeroize::{Zeroize, ZeroizeOnDrop};

use crate::crypto::{
    aead::{AeadCiphertext, Ciphertext},
    errors::RandomnessError,
};

pub mod client_as;
pub mod client_as_out;
pub mod client_ds;
pub mod client_ds_out;
pub mod client_qs;
pub mod client_references;
pub mod client_state;
pub mod connection_package;
pub mod connection_package_v1;
pub mod push_token;
pub mod welcome_attribution_info;

/// Secret that a user's contacts present to the QS to fetch the user's key
/// packages.
#[derive(
    Serialize,
    Deserialize,
    TlsSerialize,
    TlsDeserializeBytes,
    TlsSize,
    Clone,
    Zeroize,
    ZeroizeOnDrop,
    sqlx::Type,
)]
#[sqlx(transparent)]
pub struct FriendshipToken(#[serde(with = "serde_bytes")] Vec<u8>);

pub const FRIENDSHIP_TOKEN_SIZE: usize = 32;

impl FriendshipToken {
    pub fn from_bytes(token: Vec<u8>) -> Self {
        Self(token)
    }

    pub fn into_bytes(mut self) -> Vec<u8> {
        std::mem::take(&mut self.0)
    }

    pub fn random() -> Result<Self, RandomnessError> {
        let token = OpenMlsRustCrypto::default()
            .rand()
            .random_vec(FRIENDSHIP_TOKEN_SIZE)
            .map_err(|_| RandomnessError::InsufficientRandomness)?;

        Ok(Self(token))
    }

    pub fn token(&self) -> &[u8] {
        self.0.as_ref()
    }
}

impl PartialEq for FriendshipToken {
    fn eq(&self, other: &Self) -> bool {
        self.0.as_slice().ct_eq(other.0.as_slice()).into()
    }
}

impl Eq for FriendshipToken {}

impl fmt::Debug for FriendshipToken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("FriendshipToken(<redacted>)")
    }
}

/// Enum encoding the version of the Air protocol that was used to create
/// the given message.
#[derive(
    Debug,
    TlsSerialize,
    TlsDeserializeBytes,
    TlsSize,
    Clone,
    Copy,
    PartialEq,
    Eq,
    Serialize,
    Deserialize,
)]
#[repr(u8)]
#[derive(Default)]
pub enum AirProtocolVersion {
    #[default]
    Alpha,
}

// === Queue ===

#[derive(
    Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TlsSerialize, TlsDeserializeBytes, TlsSize,
)]
pub struct QueueMessage {
    pub sequence_number: u64,
    pub ciphertext: AeadCiphertext,
}

#[derive(Debug, Clone)]
pub struct EncryptedQsQueueMessageCtype;

pub type EncryptedQsQueueMessage = Ciphertext<EncryptedQsQueueMessageCtype>;

#[derive(Debug, Clone)]
pub struct EncryptedAsQueueMessageCtype;

pub type EncryptedAsQueueMessage = Ciphertext<EncryptedAsQueueMessageCtype>;

#[cfg(test)]
mod test {
    use crate::{codec::PersistenceCodec, crypto::aead::AeadCiphertext};

    use super::*;

    #[test]
    fn test_queue_message_serde_codec() {
        let message = QueueMessage {
            sequence_number: 1,
            ciphertext: AeadCiphertext::dummy(),
        };
        let bytes = PersistenceCodec::to_vec(&message).unwrap();
        let diag = cbor_diag::parse_bytes(&bytes[1..]).unwrap().to_hex();
        insta::assert_snapshot!(diag);
    }

    #[test]
    fn friendship_token_debug_is_redacted() {
        let token = FriendshipToken::from_bytes(vec![7; FRIENDSHIP_TOKEN_SIZE]);
        assert_eq!(format!("{token:?}"), "FriendshipToken(<redacted>)");
    }

    #[test]
    fn test_queue_message_serde_json() {
        let message = QueueMessage {
            sequence_number: 1,
            ciphertext: AeadCiphertext::dummy(),
        };
        insta::assert_json_snapshot!(message);
    }
}
