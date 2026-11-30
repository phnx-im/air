// SPDX-FileCopyrightText: 2023 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

use mls_assist::{
    openmls::{
        key_packages::InitKey,
        prelude::{HpkeAeadType, HpkeConfig, HpkeKdfType, HpkeKemType, HpkePublicKey},
    },
    openmls_rust_crypto::OpenMlsRustCrypto,
    openmls_traits::{
        OpenMlsProvider,
        crypto::OpenMlsCrypto,
        random::OpenMlsRand,
        types::{HpkeCiphertext, HpkePrivateKey},
    },
};
use serde::{Deserialize, Serialize};
use tls_codec::Serialize as TlsSerializeTrait;
use tracing::error;
use zeroize::Zeroizing;

use crate::identifiers::{ClientConfig, SealedClientReference};

use super::{
    RawKey,
    errors::{DecryptionError, EncryptionError, RandomnessError},
    secrets::SecretBytes,
};

pub mod trait_impls;

#[derive(Debug, Serialize, Deserialize)]
#[serde(transparent)]
pub struct EncryptionKey<KT> {
    #[serde(with = "serde_bytes")]
    key: Vec<u8>,
    _type: std::marker::PhantomData<KT>,
}

pub const HPKE_CONFIG: HpkeConfig = HpkeConfig(
    HpkeKemType::DhKem25519,
    HpkeKdfType::HkdfSha256,
    HpkeAeadType::AesGcm256,
);

/// Size of an HPKE public key under [`HPKE_CONFIG`] (X25519).
pub const HPKE_PUBLIC_KEY_SIZE: usize = 32;

impl<KT> EncryptionKey<KT> {
    fn new(bytes: Vec<u8>) -> Self {
        Self {
            key: bytes,
            _type: std::marker::PhantomData,
        }
    }

    /// Encrypts `plain_txt` to this key. Returns
    /// [`EncryptionError::EncryptionError`] if HPKE sealing fails, for example
    /// because the key isn't a valid public key for [`HPKE_CONFIG`].
    pub(crate) fn encrypt(
        &self,
        info: &[u8],
        aad: &[u8],
        plain_txt: &[u8],
    ) -> Result<HpkeCiphertext, EncryptionError> {
        let rust_crypto = OpenMlsRustCrypto::default();
        rust_crypto
            .crypto()
            .hpke_seal(HPKE_CONFIG, &self.key, info, aad, plain_txt)
            .map_err(|error| {
                error!(%error, "HPKE seal failed");
                EncryptionError::EncryptionError
            })
    }

    #[cfg(any(test, feature = "test_utils"))]
    pub fn new_for_test(bytes: Vec<u8>) -> Self {
        Self::new(bytes)
    }
}

impl<KT: RawKey> EncryptionKey<KT> {
    pub fn into_bytes(self) -> Vec<u8> {
        self.key
    }

    pub fn from_bytes(bytes: Vec<u8>) -> Self {
        Self {
            key: bytes,
            _type: std::marker::PhantomData,
        }
    }
}

#[derive(Debug, Serialize, Deserialize)]
pub struct DecryptionKey<KT> {
    decryption_key: SecretBytes,
    #[serde(bound = "")]
    encryption_key: EncryptionKey<KT>,
}

impl<KT> PartialEq for DecryptionKey<KT> {
    fn eq(&self, other: &Self) -> bool {
        self.decryption_key == other.decryption_key && self.encryption_key == other.encryption_key
    }
}

impl<KT> Eq for DecryptionKey<KT> {}

impl<KT> DecryptionKey<KT> {
    pub fn new(decryption_key: HpkePrivateKey, encryption_key: EncryptionKey<KT>) -> Self {
        Self {
            decryption_key: decryption_key.to_vec().into(),
            encryption_key,
        }
    }

    pub fn decrypt(
        &self,
        info: &[u8],
        aad: &[u8],
        ct: &HpkeCiphertext,
    ) -> Result<Vec<u8>, DecryptionError> {
        let rust_crypto = OpenMlsRustCrypto::default();
        rust_crypto
            .crypto()
            .hpke_open(HPKE_CONFIG, ct, &self.decryption_key, info, aad)
            .map_err(|_| DecryptionError::DecryptionError)
    }

    pub fn generate() -> Result<Self, RandomnessError> {
        let provider = OpenMlsRustCrypto::default();
        let key_seed = Zeroizing::new(
            provider
                .rand()
                .random_array::<32>()
                .map_err(|_| RandomnessError::InsufficientRandomness)?,
        );
        let keypair = provider
            .crypto()
            .derive_hpke_keypair(HPKE_CONFIG, key_seed.as_slice())
            .map_err(|_| RandomnessError::InsufficientRandomness)?;
        Ok(Self::new(
            keypair.private,
            EncryptionKey::new(keypair.public),
        ))
    }

    pub fn encryption_key(&self) -> &EncryptionKey<KT> {
        &self.encryption_key
    }
}

// TODO: We might want to properly fix AAD and Info at some point.
pub trait HpkeEncryptable<KT, HpkeCiphertextType: From<HpkeCiphertext>>:
    tls_codec::Serialize
{
    /// Encrypts the data with the given encryption key. Returns
    /// [`EncryptionError::SerializationError`] if the data can't be
    /// TLS-serialized and [`EncryptionError::EncryptionError`] if HPKE sealing
    /// fails.
    fn encrypt(
        &self,
        encryption_key: &EncryptionKey<KT>,
        info: &[u8],
        aad: &[u8],
    ) -> Result<HpkeCiphertextType, EncryptionError> {
        let plain_txt = self
            .tls_serialize_detached()
            .map_err(|_| EncryptionError::SerializationError)?;
        Ok(encryption_key.encrypt(info, aad, &plain_txt)?.into())
    }
}

pub trait HpkeDecryptable<KT, HpkeCiphertextType: AsRef<HpkeCiphertext>>:
    tls_codec::DeserializeBytes + Sized
{
    fn decrypt(
        ct: HpkeCiphertextType,
        decryption_key: &DecryptionKey<KT>,
        info: &[u8],
        aad: &[u8],
    ) -> Result<Self, DecryptionError> {
        let plaintext = decryption_key.decrypt(info, aad, ct.as_ref())?;
        Self::tls_deserialize_exact_bytes(&plaintext).map_err(|e| {
            error!(%e, "Error deserializing decrypted data");
            DecryptionError::DeserializationError
        })
    }
}

pub struct JoinerInfoKeyType;
pub type JoinerInfoEncryptionKey = EncryptionKey<JoinerInfoKeyType>;

// We need this From trait, because we have to work with the hpke init key from
// the KeyPackage, which we get as HpkePublicKey from OpenMLS.
impl From<HpkePublicKey> for JoinerInfoEncryptionKey {
    fn from(value: HpkePublicKey) -> Self {
        Self::new(value.as_slice().to_vec())
    }
}

impl From<InitKey> for JoinerInfoEncryptionKey {
    fn from(value: InitKey) -> Self {
        Self::new(value.as_slice().to_vec())
    }
}

pub type JoinerInfoDecryptionKey = DecryptionKey<JoinerInfoKeyType>;

// We need this From trait, because we have to work with the hpke init key from
// the KeyPackage, which we get as HpkePrivateKey and HpkePublicKey from
// OpenMLS.
impl From<(HpkePrivateKey, InitKey)> for JoinerInfoDecryptionKey {
    fn from((sk, init_key): (HpkePrivateKey, InitKey)) -> Self {
        let vec: Vec<u8> = init_key.key().as_slice().to_vec();
        DecryptionKey::new(sk, EncryptionKey::new(vec))
    }
}

#[derive(Debug)]
pub struct ClientIdKeyType;
pub type ClientIdEncryptionKey = EncryptionKey<ClientIdKeyType>;

impl RawKey for ClientIdKeyType {}

impl ClientIdEncryptionKey {
    pub fn seal_client_config(
        &self,
        client_config: ClientConfig,
    ) -> Result<SealedClientReference, EncryptionError> {
        let bytes = client_config
            .tls_serialize_detached()
            .map_err(|_| EncryptionError::SerializationError)?;
        let ciphertext = self.encrypt(&[], &[], &bytes)?;
        Ok(SealedClientReference { ciphertext })
    }
}

pub type ClientIdDecryptionKey = DecryptionKey<ClientIdKeyType>;

#[cfg(test)]
mod tests {
    use crate::identifiers::QsClientId;

    use super::*;

    #[test]
    fn encrypt_to_generated_key_succeeds() {
        let decryption_key = ClientIdDecryptionKey::generate().unwrap();
        let ciphertext = decryption_key
            .encryption_key()
            .encrypt(&[], &[], b"plaintext")
            .unwrap();
        assert_eq!(
            decryption_key.decrypt(&[], &[], &ciphertext).unwrap(),
            b"plaintext"
        );
    }

    #[test]
    fn encrypt_to_wrong_length_key_fails() {
        for len in [0, HPKE_PUBLIC_KEY_SIZE - 1, HPKE_PUBLIC_KEY_SIZE + 1] {
            let key = ClientIdEncryptionKey::new_for_test(vec![1; len]);
            assert!(key.encrypt(&[], &[], b"plaintext").is_err(), "length {len}");
        }
    }

    #[test]
    fn encrypt_to_low_order_point_fails() {
        let key = ClientIdEncryptionKey::new_for_test(vec![0; HPKE_PUBLIC_KEY_SIZE]);
        assert!(key.encrypt(&[], &[], b"plaintext").is_err());
    }

    #[test]
    fn encryptable_to_wrong_length_key_fails() {
        let key = ClientIdEncryptionKey::new_for_test(vec![1; HPKE_PUBLIC_KEY_SIZE - 1]);
        let client_config = ClientConfig {
            client_id: QsClientId::random(&mut rand::rng()),
            push_token_ear_key: None,
        };
        let result: Result<SealedClientReference, _> = client_config.encrypt(&key, &[], &[]);
        assert!(result.is_err());
    }
}
