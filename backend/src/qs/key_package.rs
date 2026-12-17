// SPDX-FileCopyrightText: 2024 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

use aircommon::{
    codec::{self, PersistenceCodec},
    identifiers::QsUserId,
    messages::FriendshipToken,
};
use airmacros::{
    DeserializeTaggedMap, DeserializeTaggedUnion, SerializeTaggedMap, SerializeTaggedUnion,
};
use airprotos::queue_service;
use apqmls::messages::{ApqKeyPackage, ApqKeyPackageIn};
use mls_assist::openmls::{key_packages::KeyPackageIn, prelude::KeyPackage};
use sha2::{Digest, Sha256};
use sqlx::{AssertSqlSafe, Connection, PgConnection, PgTransaction, query};
use tls_codec::DeserializeBytes;
#[cfg(test)]
use tls_codec::Serialize as _;
use tonic::async_trait;

use crate::qs::friendship_token_keys::{
    FriendshipTokenId, FriendshipTokenKeyError, FriendshipTokenKeys, HpkeSealed,
    KeyPackageEncryptionKey,
};

/// The kind of key package in a stored row, bound to the ciphertext by the AAD.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum KeyPackageKind {
    Mls = 1,
    Apq = 2,
}

/// The value of a stored key package row.
///
/// Used in `key_package`, `apq_key_package` and `qs_staged_key_package`.
#[derive(Debug, SerializeTaggedUnion, DeserializeTaggedUnion)]
enum StoredKeyPackage {
    /// A [`KeyPackagePlaintext`] sealed to the [`KeyPackageEncryptionKey`]
    #[tag(1)]
    HpkeMlKem1024P384(HpkeSealed),
    #[unknown]
    Unknown,
}

/// A key package as it is encoded before sealing.
#[derive(Debug, Clone, PartialEq, Eq, SerializeTaggedUnion, DeserializeTaggedUnion)]
pub(super) enum KeyPackagePlaintext {
    /// TLS-encoded MLS key package
    #[tag(1)]
    Mls(Vec<u8>),
    #[tag(2)]
    Apq(ApqKeyPackageParts),
}

/// The two halves of an APQ key package.
#[derive(Debug, Clone, PartialEq, Eq, SerializeTaggedMap, DeserializeTaggedMap)]
pub(super) struct ApqKeyPackageParts {
    /// TLS-encoded traditional key package
    #[tag(1)]
    pub(super) t_key_package: Vec<u8>,
    /// TLS-encoded post-quantum key package
    #[tag(2)]
    pub(super) pq_key_package: Vec<u8>,
}

/// Binds a sealed key package to its kind and owner's [`FriendshipTokenId`].
#[derive(Debug, SerializeTaggedMap)]
struct KeyPackageAad {
    #[tag(1)]
    kind: u8,
    #[tag(2)]
    identifier: [u8; 32],
}

impl KeyPackageAad {
    fn encode(kind: KeyPackageKind, id: &FriendshipTokenId) -> Result<Vec<u8>, codec::Error> {
        PersistenceCodec::to_vec(&Self {
            kind: kind as u8,
            identifier: *id.as_bytes(),
        })
    }
}

impl KeyPackagePlaintext {
    pub(super) fn kind(&self) -> KeyPackageKind {
        match self {
            Self::Mls(_) => KeyPackageKind::Mls,
            Self::Apq(_) => KeyPackageKind::Apq,
        }
    }
}

/// A key package sealed for storage.
pub(super) struct SealedKeyPackage {
    /// `PersistenceCodec` encoding of a [`StoredKeyPackage`]
    pub(super) stored: Vec<u8>,
    /// SHA-256 of the `PersistenceCodec`-encoded [`KeyPackagePlaintext`]
    pub(super) plaintext_hash: [u8; 32],
}

impl SealedKeyPackage {
    /// Seals `plaintext` to `encryption_key`, bound to its kind and to `id`.
    ///
    /// Fails if encoding or sealing fails.
    pub(super) fn seal(
        plaintext: &KeyPackagePlaintext,
        id: &FriendshipTokenId,
        encryption_key: &KeyPackageEncryptionKey,
    ) -> Result<Self, KeyPackageStorageError> {
        let encoded = PersistenceCodec::to_vec(plaintext)?;
        let aad = KeyPackageAad::encode(plaintext.kind(), id)?;
        let sealed = HpkeSealed::seal(encryption_key, &encoded, &aad)?;
        let stored = PersistenceCodec::to_vec(&StoredKeyPackage::HpkeMlKem1024P384(sealed))?;
        Ok(Self {
            stored,
            plaintext_hash: Sha256::digest(&encoded).into(),
        })
    }
}

/// Opens a stored key package row of `kind` with its owner's `keys`.
///
/// Fails if the row doesn't decode, uses an unknown scheme, or doesn't open
/// with `keys` and `kind`.
pub(super) fn open_key_package(
    stored: &[u8],
    kind: KeyPackageKind,
    keys: &FriendshipTokenKeys,
) -> Result<KeyPackagePlaintext, KeyPackageStorageError> {
    let sealed = match PersistenceCodec::from_slice(stored)? {
        StoredKeyPackage::HpkeMlKem1024P384(sealed) => sealed,
        StoredKeyPackage::Unknown => return Err(KeyPackageStorageError::UnknownScheme),
    };
    let aad = KeyPackageAad::encode(kind, &keys.id)?;
    let encoded = sealed.open(&keys.decryption_key, &aad)?;
    Ok(PersistenceCodec::from_slice(&encoded)?)
}

/// A user that owns key packages, with the keys they are sealed with.
pub(super) struct KeyPackageOwner {
    pub(super) user_id: QsUserId,
    pub(super) friendship_token_id: FriendshipTokenId,
    pub(super) encryption_key: KeyPackageEncryptionKey,
}

impl KeyPackageOwner {
    /// Seals `key_package` for storage under this owner.
    ///
    /// Fails if encoding or sealing fails.
    pub(super) fn seal<K>(
        &self,
        key_package: &ReceivedKeyPackage<K>,
    ) -> Result<SealedKeyPackage, KeyPackageStorageError> {
        SealedKeyPackage::seal(
            &key_package.plaintext,
            &self.friendship_token_id,
            &self.encryption_key,
        )
    }
}

/// A key package with the TLS encoding it was received in.
///
/// Key packages are stored in their received encoding, not re-encoded after
/// parsing.
#[derive(Debug, Clone)]
pub(super) struct ReceivedKeyPackage<K> {
    pub(super) key_package: K,
    plaintext: KeyPackagePlaintext,
}

impl<K> ReceivedKeyPackage<K> {
    /// Validates the key package with `validate`, keeping the received
    /// encoding.
    pub(super) fn validate<V, E>(
        self,
        validate: impl FnOnce(K) -> Result<V, E>,
    ) -> Result<ReceivedKeyPackage<V>, E> {
        Ok(ReceivedKeyPackage {
            key_package: validate(self.key_package)?,
            plaintext: self.plaintext,
        })
    }
}

impl TryFrom<queue_service::v1::KeyPackage> for ReceivedKeyPackage<KeyPackageIn> {
    type Error = tls_codec::Error;

    fn try_from(proto: queue_service::v1::KeyPackage) -> Result<Self, Self::Error> {
        Ok(Self {
            key_package: KeyPackageIn::tls_deserialize_exact_bytes(&proto.tls)?,
            plaintext: KeyPackagePlaintext::Mls(proto.tls),
        })
    }
}

impl TryFrom<queue_service::v1::ApqKeyPackage> for ReceivedKeyPackage<ApqKeyPackageIn> {
    type Error = tls_codec::Error;

    fn try_from(proto: queue_service::v1::ApqKeyPackage) -> Result<Self, Self::Error> {
        Ok(Self {
            key_package: ApqKeyPackageIn::new(
                KeyPackageIn::tls_deserialize_exact_bytes(&proto.t_key_package_tls)?,
                KeyPackageIn::tls_deserialize_exact_bytes(&proto.pq_key_package_tls)?,
            ),
            plaintext: KeyPackagePlaintext::Apq(ApqKeyPackageParts {
                t_key_package: proto.t_key_package_tls,
                pq_key_package: proto.pq_key_package_tls,
            }),
        })
    }
}

#[cfg(test)]
impl<K: StorableKeyPackage> ReceivedKeyPackage<K> {
    pub(super) fn for_test(key_package: K) -> Self {
        let plaintext = key_package.to_plaintext().unwrap();
        Self {
            key_package,
            plaintext,
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub(crate) enum KeyPackageStorageError {
    #[error(transparent)]
    Database(#[from] sqlx::Error),
    #[error("failed to encode or decode a stored key package: {0}")]
    Codec(#[from] codec::Error),
    #[error("failed to TLS-encode or decode a key package: {0}")]
    Tls(#[from] tls_codec::Error),
    #[error(transparent)]
    Crypto(#[from] FriendshipTokenKeyError),
    #[error("stored key package is sealed with a scheme this server doesn't know")]
    UnknownScheme,
    #[error("stored key package holds a {actual:?} key package instead of a {expected:?} one")]
    KindMismatch {
        expected: KeyPackageKind,
        actual: KeyPackageKind,
    },
    #[error(
        "user record {} holds neither a plaintext friendship token nor both keys \
        derived from it",
        user_id.as_uuid()
    )]
    MissingFriendshipTokenKeys { user_id: QsUserId },
}

#[async_trait]
pub(super) trait StorableKeyPackage: Sized + Send + Sync {
    const TABLE_NAME: &'static str;
    const KIND: KeyPackageKind;

    fn is_last_resort(&self) -> bool;

    #[cfg(test)]
    fn to_plaintext(&self) -> Result<KeyPackagePlaintext, tls_codec::Error>;

    fn from_plaintext(plaintext: KeyPackagePlaintext) -> Result<Self, KeyPackageStorageError>;

    async fn replace_multiple(
        txn: &mut PgTransaction<'_>,
        owner: &KeyPackageOwner,
        key_packages: &[ReceivedKeyPackage<Self>],
    ) -> Result<(), KeyPackageStorageError> {
        Self::replace_multiple_internal(txn, owner, key_packages, false).await
    }

    async fn replace_last_resort(
        txn: &mut PgTransaction<'_>,
        owner: &KeyPackageOwner,
        key_package: &ReceivedKeyPackage<Self>,
    ) -> Result<(), KeyPackageStorageError> {
        Self::replace_multiple_internal(txn, owner, std::slice::from_ref(key_package), true).await
    }

    async fn replace_multiple_internal(
        txn: &mut PgTransaction<'_>,
        owner: &KeyPackageOwner,
        key_packages: &[ReceivedKeyPackage<Self>],
        is_last_resort: bool,
    ) -> Result<(), KeyPackageStorageError> {
        if key_packages.is_empty() {
            return Ok(());
        }

        let mut stored = Vec::with_capacity(key_packages.len());
        for key_package in key_packages {
            stored.push(owner.seal(key_package)?.stored);
        }

        query(AssertSqlSafe(format!(
            "DELETE FROM {table_name} WHERE user_id = $1 AND is_last_resort = $2",
            table_name = Self::TABLE_NAME
        )))
        .bind(owner.user_id)
        .bind(is_last_resort)
        .execute(txn.as_mut())
        .await?;

        query(AssertSqlSafe(format!(
            "INSERT INTO {table_name} (user_id, key_package, is_last_resort)
            SELECT $1, key_package, $3 FROM UNNEST($2::bytea[]) AS key_package",
            table_name = Self::TABLE_NAME
        )))
        .bind(owner.user_id)
        .bind(&stored)
        .bind(is_last_resort)
        .execute(txn.as_mut())
        .await?;

        Ok(())
    }

    /// Takes a key package of the user with `friendship_token`.
    ///
    /// Deletes the key package unless it is a last resort key package.
    ///
    /// Fails if there is no such user or key package, or if the key package
    /// doesn't open with the keys of `friendship_token`. Nothing is deleted
    /// then.
    async fn load_user_key_package(
        connection: &mut PgConnection,
        friendship_token: &FriendshipToken,
    ) -> Result<Self, KeyPackageStorageError> {
        let id = FriendshipTokenId::derive(friendship_token)?;

        let mut transaction = connection.begin().await?;

        let stored = take_key_package(&mut transaction, Self::TABLE_NAME, &id)
            .await?
            .ok_or(sqlx::Error::RowNotFound)
            .inspect_err(|error| {
                tracing::error!(%error, "Failed to fetch key package");
            })?;

        let keys = FriendshipTokenKeys::derive(friendship_token)?;
        let key_package = Self::from_plaintext(open_key_package(&stored, Self::KIND, &keys)?)?;

        transaction.commit().await?;

        Ok(key_package)
    }
}

/// Takes a key package in `table_name` of the active user with `id`.
///
/// Prefers regular over last resort key packages and deletes the selected one
/// unless it is a last resort key package. Returns the stored key package, or
/// `None` if there is none.
async fn take_key_package(
    connection: &mut PgConnection,
    table_name: &str,
    id: &FriendshipTokenId,
) -> sqlx::Result<Option<Vec<u8>>> {
    sqlx::query_scalar(AssertSqlSafe(format!(
        r#"WITH selected_key_package AS (
                SELECT p.id, p.key_package, p.is_last_resort
                FROM {table_name} p
                INNER JOIN qs_user_record u ON p.user_id = u.user_id
                WHERE u.friendship_token_id = $1 AND u.deleted_at IS NULL
                ORDER BY p.is_last_resort ASC
                LIMIT 1
                FOR UPDATE OF p SKIP LOCKED
            ),

            deleted_packages AS (
                DELETE FROM {table_name}
                WHERE id IN (SELECT id FROM selected_key_package
                    WHERE is_last_resort = FALSE)
                RETURNING key_package
            )

            SELECT key_package FROM selected_key_package"#
    )))
    .bind(id)
    .fetch_optional(connection)
    .await
    .inspect_err(|error| {
        tracing::error!(%error, "Failed to fetch key package");
    })
}

impl StorableKeyPackage for KeyPackage {
    const TABLE_NAME: &'static str = "key_package";
    const KIND: KeyPackageKind = KeyPackageKind::Mls;

    fn is_last_resort(&self) -> bool {
        self.last_resort()
    }

    #[cfg(test)]
    fn to_plaintext(&self) -> Result<KeyPackagePlaintext, tls_codec::Error> {
        Ok(KeyPackagePlaintext::Mls(self.tls_serialize_detached()?))
    }

    fn from_plaintext(plaintext: KeyPackagePlaintext) -> Result<Self, KeyPackageStorageError> {
        match plaintext {
            KeyPackagePlaintext::Mls(tls) => {
                let key_package = KeyPackageIn::tls_deserialize_exact_bytes(&tls)?;
                // Validated before it was stored. The stored row is trusted
                // like the rest of the database.
                Ok(key_package.into_unchecked())
            }
            KeyPackagePlaintext::Apq(_) => Err(KeyPackageStorageError::KindMismatch {
                expected: KeyPackageKind::Mls,
                actual: KeyPackageKind::Apq,
            }),
        }
    }
}

impl StorableKeyPackage for ApqKeyPackage {
    const TABLE_NAME: &'static str = "apq_key_package";
    const KIND: KeyPackageKind = KeyPackageKind::Apq;

    fn is_last_resort(&self) -> bool {
        self.t_key_package().last_resort() && self.pq_key_package().last_resort()
    }

    #[cfg(test)]
    fn to_plaintext(&self) -> Result<KeyPackagePlaintext, tls_codec::Error> {
        Ok(KeyPackagePlaintext::Apq(ApqKeyPackageParts {
            t_key_package: self.t_key_package().tls_serialize_detached()?,
            pq_key_package: self.pq_key_package().tls_serialize_detached()?,
        }))
    }

    fn from_plaintext(plaintext: KeyPackagePlaintext) -> Result<Self, KeyPackageStorageError> {
        match plaintext {
            KeyPackagePlaintext::Apq(parts) => {
                let key_package = ApqKeyPackageIn::new(
                    KeyPackageIn::tls_deserialize_exact_bytes(&parts.t_key_package)?,
                    KeyPackageIn::tls_deserialize_exact_bytes(&parts.pq_key_package)?,
                );
                // Validated before it was stored. The stored row is trusted
                // like the rest of the database.
                Ok(key_package.unwrap_verified())
            }
            KeyPackagePlaintext::Mls(_) => Err(KeyPackageStorageError::KindMismatch {
                expected: KeyPackageKind::Apq,
                actual: KeyPackageKind::Mls,
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use rand::RngExt;
    use sqlx::PgPool;

    use crate::qs::user_record::persistence::tests::store_random_user_record_with_token;

    use super::*;

    const PINNED_TOKEN: [u8; 32] = [0x01; 32];
    /// Stored MLS key package row, sealed to the keys of [`PINNED_TOKEN`]
    const PINNED_STORED_MLS: &str = include_str!("test_vectors/stored_mls_key_package.hex");
    /// SHA-256 of the TLS encoding of the key package in [`PINNED_STORED_MLS`]
    const PINNED_MLS_SHA256: &str =
        "4427d75d0df3e64c4f96cb419f27528125aec75584982bfdd4f4a4a78dcd7b1e";
    /// Stored APQ key package row, sealed to the keys of [`PINNED_TOKEN`]
    const PINNED_STORED_APQ: &str = include_str!("test_vectors/stored_apq_key_package.hex");
    /// SHA-256 of the traditional half of [`PINNED_STORED_APQ`]
    ///
    /// The hash is over the TLS encoding of the key package.
    const PINNED_APQ_T_SHA256: &str =
        "dbb964c764797bdf9f18ecfdede36492a4d0d86ea65a238a14a6feac846d7de1";
    /// SHA-256 of the post-quantum half of [`PINNED_STORED_APQ`]
    ///
    /// The hash is over the TLS encoding of the key package.
    const PINNED_APQ_PQ_SHA256: &str =
        "8b24768f8c1f2fe8b96995e2ba937f43d25dce7bb90a690e5957cb98c1e061ec";

    type DummyKeyPackage = Vec<u8>;

    impl StorableKeyPackage for DummyKeyPackage {
        const TABLE_NAME: &'static str = "key_package";
        const KIND: KeyPackageKind = KeyPackageKind::Mls;

        fn is_last_resort(&self) -> bool {
            false
        }

        fn to_plaintext(&self) -> Result<KeyPackagePlaintext, tls_codec::Error> {
            Ok(KeyPackagePlaintext::Mls(self.clone()))
        }

        fn from_plaintext(plaintext: KeyPackagePlaintext) -> Result<Self, KeyPackageStorageError> {
            match plaintext {
                KeyPackagePlaintext::Mls(bytes) => Ok(bytes),
                KeyPackagePlaintext::Apq(_) => panic!("unexpected APQ key package"),
            }
        }
    }

    #[sqlx::test]
    async fn load_user_key_package(pool: PgPool) -> anyhow::Result<()> {
        let (user_record, friendship_token) = store_random_user_record_with_token(&pool).await?;
        let packages = store_random_key_packages(&pool, &(&user_record).into()).await?;

        let mut loaded = [None, None];

        for _ in 0..2 {
            let pkg = DummyKeyPackage::load_user_key_package(
                pool.acquire().await?.as_mut(),
                &friendship_token,
            )
            .await?;
            if pkg == packages[0] {
                loaded[0] = Some(pkg);
            } else if pkg == packages[1] {
                loaded[1] = Some(pkg);
            } else {
                panic!("Unexpected key package loaded");
            }
        }

        assert_eq!(loaded[0].as_ref().unwrap(), &packages[0]);
        assert_eq!(loaded[1].as_ref().unwrap(), &packages[1]);

        // There should be no more key packages left to load that are not marked as last resort.
        for _ in 0..10 {
            let pkg = DummyKeyPackage::load_user_key_package(
                pool.acquire().await?.as_mut(),
                &friendship_token,
            )
            .await?;
            if pkg != packages[2] {
                panic!("Unexpected key package loaded");
            }
        }

        Ok(())
    }

    #[sqlx::test]
    async fn load_user_key_package_with_other_token_fails(pool: PgPool) -> anyhow::Result<()> {
        let (user_record, _) = store_random_user_record_with_token(&pool).await?;
        store_random_key_packages(&pool, &(&user_record).into()).await?;

        let result = DummyKeyPackage::load_user_key_package(
            pool.acquire().await?.as_mut(),
            &FriendshipToken::random()?,
        )
        .await;

        assert!(
            matches!(
                result,
                Err(KeyPackageStorageError::Database(sqlx::Error::RowNotFound))
            ),
            "{result:?}"
        );
        Ok(())
    }

    #[sqlx::test]
    async fn unknown_stored_scheme_is_an_error(pool: PgPool) -> anyhow::Result<()> {
        #[derive(SerializeTaggedUnion)]
        enum FutureStoredKeyPackage {
            #[tag(2)]
            Symmetric(Vec<u8>),
        }

        let (user_record, friendship_token) = store_random_user_record_with_token(&pool).await?;
        let stored = PersistenceCodec::to_vec(&FutureStoredKeyPackage::Symmetric(vec![1, 2, 3]))?;
        sqlx::query(
            "INSERT INTO key_package (user_id, key_package, is_last_resort)
            VALUES ($1, $2, FALSE)",
        )
        .bind(user_record.user_id)
        .bind(stored)
        .execute(&pool)
        .await?;

        let result = DummyKeyPackage::load_user_key_package(
            pool.acquire().await?.as_mut(),
            &friendship_token,
        )
        .await;

        assert!(
            matches!(result, Err(KeyPackageStorageError::UnknownScheme)),
            "{result:?}"
        );
        // The failed fetch doesn't consume the key package.
        let remaining: i64 = sqlx::query_scalar("SELECT count(*) FROM key_package")
            .fetch_one(&pool)
            .await?;
        assert_eq!(remaining, 1);
        Ok(())
    }

    #[sqlx::test]
    async fn packages_are_replaced(pool: PgPool) -> anyhow::Result<()> {
        let (user_record, friendship_token) = store_random_user_record_with_token(&pool).await?;
        let keys = FriendshipTokenKeys::derive(&friendship_token)?;

        for _ in 0..2 {
            let packages = store_random_key_packages(&pool, &(&user_record).into()).await?;
            let stored: Vec<Vec<u8>> = sqlx::query_scalar("SELECT key_package FROM key_package")
                .fetch_all(&pool)
                .await?;
            let mut loaded = HashSet::new();
            for stored in stored {
                let plaintext = open_key_package(&stored, KeyPackageKind::Mls, &keys)?;
                loaded.insert(DummyKeyPackage::from_plaintext(plaintext)?);
            }
            let packages: HashSet<_> = packages.into_iter().collect();
            assert_eq!(loaded, packages);
        }

        Ok(())
    }

    #[test]
    fn sealed_key_package_is_bound_to_kind_and_identifier() -> anyhow::Result<()> {
        let keys = FriendshipTokenKeys::derive(&FriendshipToken::random()?)?;
        let other = FriendshipTokenKeys::derive(&FriendshipToken::random()?)?;
        let plaintext = KeyPackagePlaintext::Mls(b"key package".to_vec());

        let sealed =
            SealedKeyPackage::seal(&plaintext, &keys.id, keys.decryption_key.encryption_key())?;
        assert_eq!(
            open_key_package(&sealed.stored, KeyPackageKind::Mls, &keys)?,
            plaintext
        );
        assert!(open_key_package(&sealed.stored, KeyPackageKind::Apq, &keys).is_err());

        // Sealed to the right key, but bound to another user's identifier.
        let sealed =
            SealedKeyPackage::seal(&plaintext, &other.id, keys.decryption_key.encryption_key())?;
        assert!(open_key_package(&sealed.stored, KeyPackageKind::Mls, &keys).is_err());
        Ok(())
    }

    #[test]
    fn pinned_stored_mls_key_package_opens() -> anyhow::Result<()> {
        let keys =
            FriendshipTokenKeys::derive(&FriendshipToken::from_bytes(PINNED_TOKEN.to_vec()))?;
        let stored = decode_hex_lines(PINNED_STORED_MLS)?;

        let plaintext = open_key_package(&stored, KeyPackage::KIND, &keys)?;
        let key_package = KeyPackage::from_plaintext(plaintext)?;

        assert_eq!(tls_sha256(&key_package)?, PINNED_MLS_SHA256);
        Ok(())
    }

    #[test]
    fn pinned_stored_apq_key_package_opens() -> anyhow::Result<()> {
        let keys =
            FriendshipTokenKeys::derive(&FriendshipToken::from_bytes(PINNED_TOKEN.to_vec()))?;
        let stored = decode_hex_lines(PINNED_STORED_APQ)?;

        let plaintext = open_key_package(&stored, ApqKeyPackage::KIND, &keys)?;
        let key_package = ApqKeyPackage::from_plaintext(plaintext)?;

        assert_eq!(
            tls_sha256(key_package.t_key_package())?,
            PINNED_APQ_T_SHA256
        );
        assert_eq!(
            tls_sha256(key_package.pq_key_package())?,
            PINNED_APQ_PQ_SHA256
        );
        Ok(())
    }

    fn decode_hex_lines(lines: &str) -> Result<Vec<u8>, hex::FromHexError> {
        hex::decode(lines.split_whitespace().collect::<String>())
    }

    fn tls_sha256(key_package: &KeyPackage) -> Result<String, tls_codec::Error> {
        Ok(hex::encode(Sha256::digest(
            key_package.tls_serialize_detached()?,
        )))
    }

    async fn store_random_key_packages(
        pool: &PgPool,
        owner: &KeyPackageOwner,
    ) -> anyhow::Result<Vec<DummyKeyPackage>> {
        let mut rng = rand::rng();

        let a: [u8; 4] = rng.random();
        let b: [u8; 4] = rng.random();
        let last_resort: [u8; 4] = rng.random();

        let pkg_a = a.to_vec();
        let pkg_b = b.to_vec();
        let pkg_last_resort = last_resort.to_vec();

        let mut txn = pool.begin().await?;
        DummyKeyPackage::replace_multiple(
            &mut txn,
            owner,
            &[
                ReceivedKeyPackage::for_test(pkg_a.clone()),
                ReceivedKeyPackage::for_test(pkg_b.clone()),
            ],
        )
        .await?;
        DummyKeyPackage::replace_last_resort(
            &mut txn,
            owner,
            &ReceivedKeyPackage::for_test(pkg_last_resort.clone()),
        )
        .await?;
        txn.commit().await?;

        Ok(vec![pkg_a, pkg_b, pkg_last_resort])
    }
}
