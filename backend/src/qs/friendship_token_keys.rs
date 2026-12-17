// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Keys the QS derives from a user's friendship token.
//!
//! The QS stores the [`FriendshipTokenId`] and the [`KeyPackageEncryptionKey`]
//! and seals stored key packages to the encryption key.
//! Opening them needs the [`KeyPackageDecryptionKey`], which can only be derived from the
//! friendship token.

use aircommon::{
    LibraryError,
    crypto::{
        RawKey,
        errors::{DecryptionError, EncryptionError, KeyGenerationError},
        hpke::{DecryptionKey, EncryptionKey, HPKE_KEY_SEED_SIZE, HpkeKeyType, HpkeSuite},
        kdf::{KDF_KEY_SIZE, KdfDerivable, KdfKey},
        secrets::Secret,
    },
    messages::FriendshipToken,
};
use airmacros::{DeserializeTaggedMap, SerializeTaggedMap};
use mls_assist::openmls_traits::types::HpkeCiphertext;
use thiserror::Error;
use zeroize::Zeroize;

const HPKE_INFO: &[u8] = b"Air QS stored key package v1";

const IDENTIFIER_LEN: usize = 32;

/// A friendship token as the key of the QS's derivations.
struct FriendshipTokenKdfKey(Secret<KDF_KEY_SIZE>);

impl TryFrom<&FriendshipToken> for FriendshipTokenKdfKey {
    type Error = FriendshipTokenKeyError;

    fn try_from(token: &FriendshipToken) -> Result<Self, Self::Error> {
        let mut bytes: [u8; KDF_KEY_SIZE] =
            token
                .token()
                .try_into()
                .map_err(|_| FriendshipTokenKeyError::TokenLength {
                    actual: token.token().len(),
                })?;
        let key = Self(Secret::from(bytes));
        bytes.zeroize();
        Ok(key)
    }
}

impl AsRef<Secret<KDF_KEY_SIZE>> for FriendshipTokenKdfKey {
    fn as_ref(&self) -> &Secret<KDF_KEY_SIZE> {
        &self.0
    }
}

impl KdfKey for FriendshipTokenKdfKey {
    const ADDITIONAL_LABEL: &'static str = "FriendshipToken";
}

/// Identifies a user by their friendship token.
#[derive(Debug, Clone, PartialEq, Eq, sqlx::Type)]
#[sqlx(transparent)]
pub(crate) struct FriendshipTokenId([u8; IDENTIFIER_LEN]);

impl From<Secret<IDENTIFIER_LEN>> for FriendshipTokenId {
    fn from(secret: Secret<IDENTIFIER_LEN>) -> Self {
        Self(*secret.secret())
    }
}

impl KdfDerivable<FriendshipTokenKdfKey, (), IDENTIFIER_LEN> for FriendshipTokenId {
    const LABEL: &'static str = "QS friendship token identifier";
}

impl FriendshipTokenId {
    /// Derives the identifier of `token`.
    ///
    /// Fails if `token` isn't [`KDF_KEY_SIZE`] bytes or the KDF fails.
    pub(crate) fn derive(token: &FriendshipToken) -> Result<Self, FriendshipTokenKeyError> {
        Self::derive_from_key(&token.try_into()?)
    }

    fn derive_from_key(key: &FriendshipTokenKdfKey) -> Result<Self, FriendshipTokenKeyError> {
        <Self as KdfDerivable<_, _, IDENTIFIER_LEN>>::derive(key, &())
            .map_err(FriendshipTokenKeyError::Kdf)
    }

    pub(crate) fn as_bytes(&self) -> &[u8; IDENTIFIER_LEN] {
        &self.0
    }
}

/// Seed of the key pair that stored key packages are sealed with.
struct KeyPackageKeySeed(Secret<HPKE_KEY_SEED_SIZE>);

impl From<Secret<HPKE_KEY_SEED_SIZE>> for KeyPackageKeySeed {
    fn from(secret: Secret<HPKE_KEY_SEED_SIZE>) -> Self {
        Self(secret)
    }
}

impl KdfDerivable<FriendshipTokenKdfKey, (), HPKE_KEY_SEED_SIZE> for KeyPackageKeySeed {
    const LABEL: &'static str = "QS key package HPKE seed";
}

/// Marker type of the key pair that stored key packages are sealed with.
#[derive(Debug)]
pub(crate) struct KeyPackageKeyType;

impl HpkeKeyType for KeyPackageKeyType {
    const SUITE: HpkeSuite = HpkeSuite::MlKem1024P384;
}

impl RawKey for KeyPackageKeyType {}

/// HPKE public key that stored key packages are sealed to.
pub(crate) type KeyPackageEncryptionKey = EncryptionKey<KeyPackageKeyType>;

/// HPKE private key that opens stored key packages.
pub(crate) type KeyPackageDecryptionKey = DecryptionKey<KeyPackageKeyType>;

/// Everything the QS derives from one friendship token.
#[derive(Debug)]
pub(crate) struct FriendshipTokenKeys {
    pub(crate) id: FriendshipTokenId,
    pub(crate) decryption_key: KeyPackageDecryptionKey,
}

/// A plaintext sealed with HPKE in base mode.
#[derive(Debug, Clone, PartialEq, Eq, SerializeTaggedMap, DeserializeTaggedMap)]
pub(crate) struct HpkeSealed {
    #[tag(1)]
    pub(crate) kem_output: Vec<u8>,
    #[tag(2)]
    pub(crate) ciphertext: Vec<u8>,
}

#[derive(Debug, Error)]
pub(crate) enum FriendshipTokenKeyError {
    #[error("friendship token is {actual} bytes instead of {KDF_KEY_SIZE}")]
    TokenLength { actual: usize },
    #[error("failed to derive a value from the friendship token with the KDF")]
    Kdf(#[source] LibraryError),
    #[error("failed to derive the key package key pair from the friendship token")]
    DeriveKeyPair(#[source] KeyGenerationError),
    #[error("failed to seal a key package to the friendship token's encryption key")]
    Seal(#[source] EncryptionError),
    #[error("failed to open a sealed key package with the friendship token's decryption key")]
    Open(#[source] DecryptionError),
}

impl FriendshipTokenKeys {
    /// Derives the identifier and the key package key pair from `token`.
    ///
    /// Fails if `token` isn't [`KDF_KEY_SIZE`] bytes, or if the KDF or the key
    /// pair derivation fails.
    pub(crate) fn derive(token: &FriendshipToken) -> Result<Self, FriendshipTokenKeyError> {
        let key = FriendshipTokenKdfKey::try_from(token)?;
        let id = FriendshipTokenId::derive_from_key(&key)?;
        let seed = <KeyPackageKeySeed as KdfDerivable<_, _, HPKE_KEY_SEED_SIZE>>::derive(&key, &())
            .map_err(FriendshipTokenKeyError::Kdf)?;
        let decryption_key = KeyPackageDecryptionKey::derive(&seed.0)
            .map_err(FriendshipTokenKeyError::DeriveKeyPair)?;
        Ok(Self { id, decryption_key })
    }
}

impl HpkeSealed {
    /// Seals `plaintext` to `encryption_key`, binding it to `aad`.
    ///
    /// Fails if sealing fails, for example because `encryption_key` isn't a
    /// valid `MLKEM1024-P384` public key.
    pub(crate) fn seal(
        encryption_key: &KeyPackageEncryptionKey,
        plaintext: &[u8],
        aad: &[u8],
    ) -> Result<Self, FriendshipTokenKeyError> {
        let HpkeCiphertext {
            kem_output,
            ciphertext,
        } = encryption_key
            .encrypt(HPKE_INFO, aad, plaintext)
            .map_err(FriendshipTokenKeyError::Seal)?;
        Ok(Self {
            kem_output: kem_output.into(),
            ciphertext: ciphertext.into(),
        })
    }

    /// Opens this ciphertext with `decryption_key` and `aad`.
    ///
    /// Fails if it was sealed to a different key or with a different `aad`.
    pub(crate) fn open(
        &self,
        decryption_key: &KeyPackageDecryptionKey,
        aad: &[u8],
    ) -> Result<Vec<u8>, FriendshipTokenKeyError> {
        let ciphertext = HpkeCiphertext {
            kem_output: self.kem_output.clone().into(),
            ciphertext: self.ciphertext.clone().into(),
        };
        decryption_key
            .decrypt(HPKE_INFO, aad, &ciphertext)
            .map_err(FriendshipTokenKeyError::Open)
    }
}

#[cfg(test)]
mod tests {
    use aircommon::codec::PersistenceCodec;
    use sha2::{Digest, Sha256};

    use super::*;

    const PINNED_TOKEN: [u8; 32] = [0x01; 32];
    const PINNED_IDENTIFIER: &str =
        "d027deaffc3820bf9b09808af2df1d669931dd113b9ba7292b56b24271b66957";
    const PINNED_ENCRYPTION_KEY_SHA256: &str =
        "fa5ba40f6063739dbbcbca32f9965f1d6c98021b98fd3c43659006045b2b108a";
    const PINNED_PLAINTEXT: &[u8] = b"pinned key package plaintext";
    const PINNED_AAD: &[u8] = b"pinned key package aad";
    /// [`PINNED_PLAINTEXT`] sealed to the encryption key of [`PINNED_TOKEN`].
    ///
    /// `PersistenceCodec` encoding of an [`HpkeSealed`], with [`PINNED_AAD`] as
    /// the AAD.
    const PINNED_SEALED: &str = concat!(
        "01a201590681e81daeeb5c445aaed5305f2d398ca9c530ce414317563a1894225a546cde3f7454b916cd4661",
        "291b92ac2baeca98302d121b66de968e2e097f39a531d23a49a3279ac796d10a4139dc8a59f3e1b1b6f9a489",
        "a106c2d31fa319adbe9a8ee43c6522e76fe36b15697045205c70b94dc25377e8394dc1de271ed79abcd96f63",
        "61814a394dd67289884cde0350c13bf3e900dfa60c6f2486980f3a2d2864523ea479fe678050097f81d9a3df",
        "1cd7587b22dc12c85530cd57d57ea2815b125d9f15228d28a71bfa3eae65532f07ad171d443b79be112fd82e",
        "5dc9ddfaa8b63aaceda4ddedbbb649c12c996da25ccea68f2211d8adea52100dde561b2d9670c9a0e6305c9f",
        "1e5e393f5dbde88419abc3d3c4ea1d4663a58564b8ce9df595ffab7e27c9b4ebc26c0107180170ee044bed50",
        "6f3e4d79ea2c229281ffe4bbc028f6137bd8da88d1e3f0bd6b1ca9cca1b898edb5f1bd9fdbba2c0224ba6b50",
        "788870165b91bc9d5cb497befaaad1a831bb84db7ce6243167724dd0ed46f20cfaa4ffac2302f623ef21c73d",
        "d9bae6d5093ca63cf4fc6e4365b21dd1233228e478c93c819e3dae3f5566aa8a4780a29b6358d2a5cb0351c0",
        "c025d913ce9e7e6c2cfa0c1ea9e4af6c9f17aa3ea26ea32e771e91570934031969509ec1e542f17d490a62ac",
        "ec9e24cb4d4aca648413d4713910b96b81bd749c03707a863b7b80a8b2e229a46ac981e8434a0ec27706c796",
        "44e05eb8525ee78daed8c443e43a434d67e7110137ac6b3e371cbd0ae5ab52cb3432c728b3ede498ea12d313",
        "1ee407f105a7ca828fef44a51e95204446a87afefd792bbaa255efc913eb10edddee134cf9fd580421636203",
        "03e25e98d8dd3bf9531e85fda5797b36a6735ba48f0da829680e5f0e9dd443f560995cfceaf2344f7321b2bf",
        "3c44c982b59f859bf127e6ef61d653e94ee4dd622cbbcdb90d3f34059090c423a62e3f298a94cdc299aa47fa",
        "089be6d5578076e6e7fe666d34a5ad3aa94c9af6410c42fb49d8bb8226aa8b4d5abb949ab78a8be6d4750c38",
        "d41d2055b4dd2d32ee741675b39fab76473c7168526a3435699e88d5dfd58ecc52e774d5a562dda3ab52aac3",
        "345c5346cc7c777fd5f459716141e4fddd15141dce99208759d19820f7ca3f0d36caad572fbc6ac5a78d04ca",
        "1f4ac623c8885fa1c0dc9dee805368f3248ae3b88a58ce8e38a1156cc2d2d7f2bf35b0632588dfadfca4efc0",
        "3545088d5abf24cf3e990e0f23625b3ceab1825688361c9673d74563c49a5f754ae5d9366e0f2ca8f1eb1ea9",
        "4721ae07703c6723cd7422ea03749981edd80b218fb20c72e4ec9b83b59e313b6b909105200d30816422ea2a",
        "1060b7027856b03bcc4d530687e604a58509f5b784f464d1c856972f55ee30c5371c919abf8594d0daf4f2a6",
        "59814b907ef50131efc0c37929d597e528283675351dabc71b643908b2370bf2d24a59b159574e14a54912cc",
        "a66e0cb17c92266faa17c011e562edd8c64280e93b46385c4e2c26c0b41ff8729ded149bc1a115b855cb593e",
        "41a1091c5bfdafd74845e3e2dccccfe1ad6940612af485caac8bec8e204178fe67f86bea160df59168914dea",
        "15e4010f9e19a62c64bf381fec4161b9c992d42a11d6cb566c8577dbec09d8f771262208f2963092df2a81f4",
        "426b346094c27f0572640ce0e5381470d82fb9f27f39b8cb3c8f39a68eae8db460f828114c5777da62345f5e",
        "9ff3ac8e68dafeb76dff642515c67fdcf3902caae0dcf7ecda3cff341de5200aa0f474a4c2370d87d9fca581",
        "9b919b5ca323306b20166cec4127cc0b77879794bfdca91efc6e066bc48e4f9675978c6f50492d5eca83aa37",
        "6d530bfe3d79bc20edb6fef32ed861f1e6a97e0986f44e976ccb286504fea98318d555d1f73493ac863942cf",
        "2424ee223f8e98c3b0fda39c6d2c9819054911428c4dec4c18813512e570b2471aacad8f91be24abfee2b631",
        "ce690e7bcc80a854ebb267b025cdaa3f529053942ad7053616035be389473c692da1b7019e8c932e9bf46dc3",
        "a7fdad33a2d0cfe4b0ccd7bd0312b085aad754928659e06c01eb4df93634f9e6c1515acf48e399b6a3ce4fb4",
        "380213545f940a77d3c5f349b28c1104e4303c06dd4eb655f09f93444f0248eb07366bc1065ad13de0bf43d8",
        "49157db2e725b56877779e099701dae62604b40121a709724a4ffc088e341da2fef204756a5d65ef12ca6965",
        "25480047d67b5cea5c6d5f50251d7351494b3529f646d1d5219704df73f5a0f53d1b236cb3452dba6e8270a6",
        "cd1588be4793fdf719ffe1af934411c710d0c0a260a5266dff935955e66069f5adbbda23a0db45bcc07c2502",
        "582c917709a8306026f896997cf1389f74633435c178dbf5c1247fe0e27954546bd52332d41baf3f262fbd67",
        "2d15",
    );

    fn derive(token: [u8; 32]) -> FriendshipTokenKeys {
        FriendshipTokenKeys::derive(&FriendshipToken::from_bytes(token.to_vec())).unwrap()
    }

    fn encryption_key_bytes(keys: &FriendshipTokenKeys) -> Vec<u8> {
        keys.decryption_key.encryption_key().clone().into_bytes()
    }

    fn hpke_seed(token: [u8; 32]) -> [u8; HPKE_KEY_SEED_SIZE] {
        let seed = <KeyPackageKeySeed as KdfDerivable<_, _, HPKE_KEY_SEED_SIZE>>::derive(
            &FriendshipTokenKdfKey::try_from(&FriendshipToken::from_bytes(token.to_vec())).unwrap(),
            &(),
        )
        .unwrap();
        *seed.0.secret()
    }

    #[test]
    fn derivation_matches_pinned_vectors() {
        let keys = derive(PINNED_TOKEN);

        assert_eq!(hex::encode(keys.id.0), PINNED_IDENTIFIER);
        assert_eq!(
            hex::encode(Sha256::digest(encryption_key_bytes(&keys))),
            PINNED_ENCRYPTION_KEY_SHA256
        );
    }

    #[test]
    fn identifier_derivation_matches_pinned_vector() {
        let id =
            FriendshipTokenId::derive(&FriendshipToken::from_bytes(PINNED_TOKEN.to_vec())).unwrap();

        assert_eq!(hex::encode(id.0), PINNED_IDENTIFIER);
    }

    #[test]
    fn pinned_sealed_key_package_opens() {
        let keys = derive(PINNED_TOKEN);
        let sealed: HpkeSealed =
            PersistenceCodec::from_slice(&hex::decode(PINNED_SEALED).unwrap()).unwrap();

        let plaintext = sealed.open(&keys.decryption_key, PINNED_AAD).unwrap();

        assert_eq!(plaintext, PINNED_PLAINTEXT);
    }

    #[test]
    fn derived_values_are_distinct() {
        let keys = derive(PINNED_TOKEN);
        let encryption_key = encryption_key_bytes(&keys);
        let seed = hpke_seed(PINNED_TOKEN);

        assert_eq!(encryption_key.len(), 1665);
        assert_ne!(keys.id.0, seed);
        assert!(!contains(&encryption_key, &keys.id.0));
        assert!(!contains(&encryption_key, &seed));
    }

    #[test]
    fn derivation_is_deterministic() {
        let first = derive(PINNED_TOKEN);
        let second = derive(PINNED_TOKEN);

        assert_eq!(first.id, second.id);
        assert_eq!(
            first.decryption_key.encryption_key(),
            second.decryption_key.encryption_key()
        );
        assert_eq!(first.decryption_key, second.decryption_key);
    }

    #[test]
    fn different_tokens_derive_different_keys() {
        let first = derive(PINNED_TOKEN);
        let second = derive([0x02; 32]);

        assert_ne!(first.id, second.id);
        assert_ne!(
            first.decryption_key.encryption_key(),
            second.decryption_key.encryption_key()
        );
        assert_ne!(hpke_seed(PINNED_TOKEN), hpke_seed([0x02; 32]));
    }

    #[test]
    fn derivation_rejects_token_of_other_length() {
        for len in [0, 31, 33] {
            let token = FriendshipToken::from_bytes(vec![0x01; len]);

            let result = FriendshipTokenKeys::derive(&token);

            assert!(matches!(
                result,
                Err(FriendshipTokenKeyError::TokenLength { actual }) if actual == len
            ));
        }
    }

    #[test]
    fn seal_open_round_trip() {
        let keys = derive(PINNED_TOKEN);

        let sealed =
            HpkeSealed::seal(keys.decryption_key.encryption_key(), b"key package", b"aad").unwrap();
        let plaintext = sealed.open(&keys.decryption_key, b"aad").unwrap();

        assert_eq!(plaintext, b"key package");
    }

    #[test]
    fn open_fails_with_wrong_aad() {
        let keys = derive(PINNED_TOKEN);

        let sealed =
            HpkeSealed::seal(keys.decryption_key.encryption_key(), b"key package", b"aad").unwrap();
        let result = sealed.open(&keys.decryption_key, b"other aad");

        assert!(matches!(result, Err(FriendshipTokenKeyError::Open(_))));
    }

    #[test]
    fn open_fails_with_key_from_other_token() {
        let keys = derive(PINNED_TOKEN);
        let other = derive([0x02; 32]);

        let sealed =
            HpkeSealed::seal(keys.decryption_key.encryption_key(), b"key package", b"aad").unwrap();
        let result = sealed.open(&other.decryption_key, b"aad");

        assert!(matches!(result, Err(FriendshipTokenKeyError::Open(_))));
    }

    fn contains(haystack: &[u8], needle: &[u8]) -> bool {
        haystack
            .windows(needle.len())
            .any(|window| window == needle)
    }
}
