// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

use aircommon::{identifiers::QsUserId, virtual_client::KeyPackageBatchId};
use airprotos::queue_service::v1::{ApqKeyPackage, KeyPackage};
use chrono::{DateTime, Utc};
use sqlx::{PgExecutor, PgPool, PgTransaction, query, query_as, query_scalar};
use tokio::task::spawn_blocking;
use tokio_stream::StreamExt;
use tracing::error;

use crate::qs::key_package::{
    KeyPackageOwner, KeyPackageStorageError, SealedKeyPackage, StorableKeyPackage,
    ValidatedKeyPackage,
};

/// How long to keep a batch of staged key packages around
const STAGED_KEY_PACKAGES_BATCH_TTL: chrono::Duration = chrono::Duration::minutes(5);

/// Unexpired batches one user may have staged at once.
///
/// A device stages one batch per upload and a new one for each retry, so a
/// user needs a few per device.
pub(in crate::qs) const MAX_STAGED_BATCHES_PER_USER: i64 = 32;

/// A batch of key packages to be staged.
pub(super) struct StagedKeyPackages {
    pub user_id: QsUserId,
    pub batch_id: KeyPackageBatchId,
    /// Traditional key packages
    pub key_packages: Vec<StagedKeyPackage>,
    /// APQ key packages
    pub apq_key_packages: Vec<StagedKeyPackage>,
}

/// A key package of a staged batch, sealed to its owner.
pub(super) struct StagedKeyPackage {
    pub sealed: SealedKeyPackage,
    pub is_last_resort: bool,
}

impl StagedKeyPackage {
    /// Seals `key_package` to `owner` for staging.
    ///
    /// Fails if encoding or sealing fails.
    pub(super) fn new(
        owner: &KeyPackageOwner,
        key_package: ValidatedKeyPackage<impl StorableKeyPackage>,
    ) -> Result<Self, KeyPackageStorageError> {
        Ok(Self {
            sealed: owner.seal(key_package.received)?,
            is_last_resort: key_package.is_last_resort,
        })
    }
}

impl StagedKeyPackages {
    /// Seals the key packages to `owner` as the batch `batch_id`.
    ///
    /// Fails if encoding or sealing fails.
    pub(super) async fn seal(
        owner: KeyPackageOwner,
        batch_id: KeyPackageBatchId,
        key_packages: Vec<ValidatedKeyPackage<KeyPackage>>,
        apq_key_packages: Vec<ValidatedKeyPackage<ApqKeyPackage>>,
    ) -> Result<Self, KeyPackageStorageError> {
        // Sealing a batch is CPU bound
        spawn_blocking(move || {
            Ok(Self {
                user_id: owner.user_id,
                batch_id,
                key_packages: key_packages
                    .into_iter()
                    .map(|key_package| StagedKeyPackage::new(&owner, key_package))
                    .collect::<Result<_, _>>()?,
                apq_key_packages: apq_key_packages
                    .into_iter()
                    .map(|key_package| StagedKeyPackage::new(&owner, key_package))
                    .collect::<Result<_, _>>()?,
            })
        })
        .await?
    }

    /// Stages a key package batch for `(user, epoch, leaf_index, generation)`.
    ///
    /// This function is idempotent in the following sense: if the batch
    /// already exists for the given tuple, it is checked that the key packages
    /// are exactly the same (the order of the key packages is *important*). If
    /// the key packages are different, an error is returned. Key packages are
    /// compared by their plaintext hash, since sealing the same key package
    /// twice yields different ciphertexts.
    ///
    /// A new batch is rejected when the user already has
    /// `MAX_STAGED_BATCHES_PER_USER` unexpired batches.
    pub(super) async fn stage(
        &self,
        txn: &mut PgTransaction<'_>,
    ) -> Result<(), StageKeyPackageError> {
        let epoch_id = self.batch_id.epoch_id.as_bytes();
        let cutoff = Utc::now() - STAGED_KEY_PACKAGES_BATCH_TTL;
        let other_batches = query_scalar!(
            r#"SELECT count(*) AS "count!"
            FROM qs_staged_key_package_batch
            WHERE user_id = $1 AND created_at >= $2
                AND NOT (epoch_id = $3 AND leaf_index = $4 AND generation = $5)"#,
            self.user_id as _,
            cutoff,
            epoch_id,
            self.batch_id.leaf_index.u32() as i64,
            self.batch_id.generation as i64,
        )
        .fetch_one(txn.as_mut())
        .await?;
        if other_batches >= MAX_STAGED_BATCHES_PER_USER {
            return Err(StageKeyPackageError::TooManyBatches);
        }

        let batch_id = query_scalar!(
            "INSERT INTO qs_staged_key_package_batch (user_id, epoch_id, leaf_index, generation)
            VALUES ($1, $2, $3, $4)
            ON CONFLICT (user_id, epoch_id, leaf_index, generation) DO NOTHING
            RETURNING id",
            self.user_id as _,
            epoch_id,
            self.batch_id.leaf_index.u32() as i64,
            self.batch_id.generation as i64,
        )
        .fetch_optional(txn.as_mut())
        .await?;

        if let Some(batch_id) = batch_id {
            // Fresh batch
            let key_packages = self.key_packages.iter().map(|kp| (kp, false));
            let apq_key_packages = self.apq_key_packages.iter().map(|kp| (kp, true));
            for (key_package, is_apq) in key_packages.chain(apq_key_packages) {
                query!(
                    "INSERT INTO qs_staged_key_package (
                        batch_id, key_package, key_package_hash, is_last_resort, is_apq
                    )
                    VALUES ($1, $2, $3, $4, $5)",
                    batch_id,
                    &key_package.sealed.stored,
                    key_package.sealed.plaintext_hash.as_slice(),
                    key_package.is_last_resort,
                    is_apq,
                )
                .execute(txn.as_mut())
                .await?;
            }
        } else {
            let epoch_id = self.batch_id.epoch_id.as_bytes();
            let Some(local_batch_id) = query_scalar!(
                "SELECT id FROM qs_staged_key_package_batch
                WHERE user_id = $1 AND epoch_id = $2 AND leaf_index = $3 AND generation = $4",
                self.user_id as _,
                epoch_id,
                self.batch_id.leaf_index.u32() as i64,
                self.batch_id.generation as i64,
            )
            .fetch_optional(txn.as_mut())
            .await?
            else {
                // Batch already consumed
                return Ok(());
            };

            // Existing batch => check that the key packages are the same => idempotency
            struct Row {
                key_package_hash: Option<Vec<u8>>,
                is_last_resort: bool,
                is_apq: bool,
            }

            let mut rows = query_as!(
                Row,
                "SELECT key_package_hash, is_last_resort, is_apq
                FROM qs_staged_key_package
                WHERE batch_id = $1
                ORDER BY id ASC",
                local_batch_id
            )
            .fetch(txn.as_mut());

            let mut num_t = 0;
            let mut num_apq = 0;

            while let Some(row) = rows.next().await {
                let row = row?;
                let (key_packages, next) = if row.is_apq {
                    (&self.apq_key_packages, &mut num_apq)
                } else {
                    (&self.key_packages, &mut num_t)
                };
                let key_package = key_packages
                    .get(*next)
                    .ok_or(StageKeyPackageError::MissingKeyPackage)?;
                *next += 1;
                let hash = key_package.sealed.plaintext_hash.as_slice();
                if row.is_last_resort != key_package.is_last_resort
                    || row.key_package_hash.as_deref() != Some(hash)
                {
                    return Err(StageKeyPackageError::KeyPackageMismatch);
                }
            }

            if num_t != self.key_packages.len() || num_apq != self.apq_key_packages.len() {
                return Err(StageKeyPackageError::MissingKeyPackage);
            }
        }

        Ok(())
    }

    /// Delete all staged key packages that are older than the given `DateTime`.
    pub(super) async fn delete_expired(
        executor: impl PgExecutor<'_>,
        older_than: DateTime<Utc>,
    ) -> sqlx::Result<()> {
        query!(
            "DELETE FROM qs_staged_key_package_batch WHERE created_at < $1",
            older_than,
        )
        .execute(executor)
        .await?;
        Ok(())
    }

    pub(crate) async fn promote(
        txn: &mut PgTransaction<'_>,
        user_id: &QsUserId,
        batch_id: &KeyPackageBatchId,
    ) -> sqlx::Result<()> {
        // Lock the user record to serialize the promotes (no key, so that we can update the row
        // depending on this user id).
        let locked = query_scalar!(
            r#"SELECT 1 AS "locked!"
            FROM qs_user_record
            WHERE user_id = $1 AND deleted_at IS NULL
            FOR NO KEY UPDATE"#,
            user_id as _,
        )
        .fetch_optional(txn.as_mut())
        .await?;
        if locked.is_none() {
            // User is gone or deleted => nothing to promote
            return Ok(());
        }

        // Get the batch ID and lock it for update.
        let epoch_id = batch_id.epoch_id.as_bytes();
        let Some(batch_id) = query_scalar!(
            "SELECT id FROM qs_staged_key_package_batch
            WHERE user_id = $1 AND epoch_id = $2 AND leaf_index = $3 AND generation = $4
            FOR UPDATE",
            user_id as _,
            epoch_id,
            batch_id.leaf_index.u32() as i64,
            batch_id.generation as i64,
        )
        .fetch_optional(txn.as_mut())
        .await?
        else {
            // No batch found, nothing to promote => replay defense
            return Ok(());
        };

        // Lock the user's client records in ascending client id order. Must be the same order as in
        // `load_client_ids` to avoid deadlocks.
        query!(
            "SELECT client_id FROM qs_client_record
            WHERE user_id = $1 AND deleted_at IS NULL
            ORDER BY client_id
            FOR UPDATE",
            user_id as _,
        )
        .fetch_all(txn.as_mut())
        .await?;

        // Delete all T key packages of this user: last resort packages are deleted if the batch
        // contains at least one T last resort key package.
        query!(
            "WITH lr AS (
                SELECT
                    coalesce(bool_or(is_last_resort)
                        FILTER (WHERE is_apq = false), false) AS has
                FROM qs_staged_key_package
                WHERE batch_id = $1
            )
            DELETE FROM key_package
            WHERE user_id = $2
                AND (NOT is_last_resort OR (SELECT has FROM lr))
            ",
            batch_id,
            user_id as _,
        )
        .execute(txn.as_mut())
        .await?;

        // Delete all APQ key packages of this user: last resort packages are deleted if the batch
        // contains at least one APQ last resort key package.
        query!(
            "WITH lr AS (
                SELECT
                    coalesce(bool_or(is_last_resort)
                        FILTER (WHERE is_apq = true), false) AS has
                FROM qs_staged_key_package
                WHERE batch_id = $1
            )
            DELETE FROM apq_key_package
            WHERE user_id = $2
                AND (NOT is_last_resort OR (SELECT has FROM lr))
            ",
            batch_id,
            user_id as _,
        )
        .execute(txn.as_mut())
        .await?;

        // Copy all T key packages for this user from the staged table to the T key package table.
        query!(
            "INSERT INTO key_package (user_id, key_package, is_last_resort)
            SELECT $1, key_package, is_last_resort
            FROM qs_staged_key_package
            WHERE batch_id = $2 AND is_apq = false
            ",
            user_id as _,
            batch_id,
        )
        .execute(txn.as_mut())
        .await?;

        // Copy all APQ key packages of this user from the staged table to the APQ key package
        // table.
        query!(
            "INSERT INTO apq_key_package (user_id, key_package, is_last_resort)
            SELECT $1, key_package, is_last_resort
            FROM qs_staged_key_package
            WHERE batch_id = $2 AND is_apq = true
            ",
            user_id as _,
            batch_id,
        )
        .execute(txn.as_mut())
        .await?;

        // Delete the staged key packages batch.
        query!(
            "DELETE FROM qs_staged_key_package_batch WHERE id = $1",
            batch_id,
        )
        .execute(txn.as_mut())
        .await?;

        Ok(())
    }

    /// Delete all staged key packages that are expired now.
    ///
    /// TTL of a staged key package batch is `STAGED_KEY_PACKAGES_BATCH_TTL`.
    pub(crate) async fn delete_expired_now(pool: &PgPool) {
        let cutoff = Utc::now() - STAGED_KEY_PACKAGES_BATCH_TTL;
        if let Err(error) = Self::delete_expired(pool, cutoff).await {
            error!(%error, "Failed to delete expired staged key packages");
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub(crate) enum StageKeyPackageError {
    #[error(transparent)]
    Sqlx(#[from] sqlx::Error),
    #[error("missing key package")]
    MissingKeyPackage,
    #[error("key package mismatch")]
    KeyPackageMismatch,
    #[error("too many staged key package batches")]
    TooManyBatches,
}

#[cfg(test)]
pub(crate) mod tests {
    use aircommon::mls_group_config::default_leaf_node_capabilities;
    use airprotos::queue_service;
    use apqmls::{
        ApqCiphersuite,
        authentication::{ApqCredentialWithKey, ApqSignatureKeyPair, ApqSignatureScheme},
        messages::ApqKeyPackage,
    };
    use chrono::Duration;
    use mls_assist::{
        openmls::{
            components::vc_derivation_info::EpochId,
            prelude::{Ciphersuite, KeyPackage, LeafNodeIndex},
        },
        openmls_rust_crypto::OpenMlsRustCrypto,
    };
    use sqlx::PgPool;

    use crate::qs::{
        client_api::key_packages::tests::{apq_key_package_proto, key_package_proto},
        client_record::persistence::tests::store_random_client_record,
        key_package::{KeyPackageOwner, StorableKeyPackage},
        user_record::{
            UserRecord,
            persistence::tests::{store_random_user_record, store_random_user_record_with_token},
        },
    };

    use super::*;

    pub(crate) fn build_apq_key_package(last_resort: bool) -> ApqKeyPackage {
        let provider = OpenMlsRustCrypto::default();
        // The T and PQ ciphersuites have different hash sizes (SHA256 vs
        // SHA384) to exercise the cross-suite KDF path. Both use Ed25519
        // signatures; ML-DSA key generation would overflow the test stack.
        let ciphersuite = ApqCiphersuite::new(
            Ciphersuite::MLS_128_DHKEMX25519_AES128GCM_SHA256_Ed25519,
            Ciphersuite::MLS_128_MLKEM768_AES256GCM_SHA384_Ed25519,
        );
        let scheme = ApqSignatureScheme::from(ciphersuite);
        let signer = ApqSignatureKeyPair::new(scheme).unwrap();

        let credential = ApqCredentialWithKey::new(b"test-client", &signer);
        let mut builder =
            ApqKeyPackage::builder().leaf_node_capabilities(default_leaf_node_capabilities());
        if last_resort {
            builder = builder.mark_as_last_resort();
        }
        builder
            .build(&provider, ciphersuite, &signer, credential)
            .unwrap()
            .into_key_package()
    }

    /// A plain key package is just the traditional half of a freshly built APQ key package.
    pub(crate) fn build_key_package(last_resort: bool) -> KeyPackage {
        build_apq_key_package(last_resort).t_key_package().clone()
    }

    pub(in crate::qs) fn validated_key_package(
        key_package: &KeyPackage,
    ) -> ValidatedKeyPackage<queue_service::v1::KeyPackage> {
        ValidatedKeyPackage {
            received: key_package_proto(key_package),
            is_last_resort: key_package.last_resort(),
        }
    }

    pub(in crate::qs) fn validated_apq_key_package(
        key_package: &ApqKeyPackage,
    ) -> ValidatedKeyPackage<queue_service::v1::ApqKeyPackage> {
        ValidatedKeyPackage {
            received: apq_key_package_proto(key_package),
            is_last_resort: key_package.t_key_package().last_resort()
                && key_package.pq_key_package().last_resort(),
        }
    }

    /// Seals the key packages to `user` and returns them as a batch.
    fn staged(
        user: &UserRecord,
        generation: u32,
        key_packages: Vec<KeyPackage>,
        apq_key_packages: Vec<ApqKeyPackage>,
    ) -> StagedKeyPackages {
        let owner = KeyPackageOwner::from(user);
        StagedKeyPackages {
            user_id: user.user_id,
            batch_id: KeyPackageBatchId {
                epoch_id: EpochId::new(b"epoch-1".to_vec()),
                leaf_index: LeafNodeIndex::new(0),
                generation,
            },
            key_packages: key_packages
                .iter()
                .map(|key_package| {
                    StagedKeyPackage::new(&owner, validated_key_package(key_package)).unwrap()
                })
                .collect(),
            apq_key_packages: apq_key_packages
                .iter()
                .map(|key_package| {
                    StagedKeyPackage::new(&owner, validated_apq_key_package(key_package)).unwrap()
                })
                .collect(),
        }
    }

    /// Returns `(batch_count, key_package_count)`.
    async fn counts(pool: &PgPool) -> anyhow::Result<(i64, i64)> {
        let batches = sqlx::query_scalar!("SELECT count(*) FROM qs_staged_key_package_batch")
            .fetch_one(pool)
            .await?
            .unwrap_or(0);
        let entries = sqlx::query_scalar!("SELECT count(*) FROM qs_staged_key_package")
            .fetch_one(pool)
            .await?
            .unwrap_or(0);
        Ok((batches, entries))
    }

    #[sqlx::test]
    async fn stage_fresh_batch(pool: PgPool) -> anyhow::Result<()> {
        let user = store_random_user_record(&pool).await?;
        let skp = staged(
            &user,
            1,
            vec![build_key_package(false), build_key_package(true)],
            vec![build_apq_key_package(false)],
        );

        let mut txn = pool.begin().await?;
        skp.stage(&mut txn).await?;
        txn.commit().await?;

        // One batch, three entries (two plain + one APQ).
        assert_eq!(counts(&pool).await?, (1, 3));
        Ok(())
    }

    #[sqlx::test]
    async fn restage_identical_is_noop(pool: PgPool) -> anyhow::Result<()> {
        let user = store_random_user_record(&pool).await?;
        let key_packages = vec![build_key_package(false), build_key_package(true)];
        let apq_key_packages = vec![build_apq_key_package(true), build_apq_key_package(false)];
        let first = staged(&user, 1, key_packages.clone(), apq_key_packages.clone());
        let second = staged(&user, 1, key_packages, apq_key_packages);
        // Sealing the same key package twice yields different ciphertexts.
        assert_ne!(
            first.key_packages[0].sealed.stored,
            second.key_packages[0].sealed.stored
        );

        for batch in [&first, &second] {
            let mut txn = pool.begin().await?;
            batch.stage(&mut txn).await?;
            txn.commit().await?;
        }

        // The second stage is a no-op
        assert_eq!(counts(&pool).await?, (1, 4));
        Ok(())
    }

    #[sqlx::test]
    async fn restage_different_rejects(pool: PgPool) -> anyhow::Result<()> {
        let user = store_random_user_record(&pool).await?;

        let first = staged(&user, 1, vec![build_key_package(false)], vec![]);
        let mut txn = pool.begin().await?;
        first.stage(&mut txn).await?;
        txn.commit().await?;

        // Same (user, epoch, leaf_index, generation), but a different key package => reject.
        let second = staged(&user, 1, vec![build_key_package(false)], vec![]);
        let mut txn = pool.begin().await?;
        let result = second.stage(&mut txn).await;
        assert!(matches!(
            result,
            Err(StageKeyPackageError::KeyPackageMismatch)
        ));
        Ok(())
    }

    #[sqlx::test]
    async fn restage_fewer_packages_rejects(pool: PgPool) -> anyhow::Result<()> {
        let user = store_random_user_record(&pool).await?;
        let kp = build_key_package(false);

        let first = staged(&user, 1, vec![kp.clone(), build_key_package(false)], vec![]);
        let mut txn = pool.begin().await?;
        first.stage(&mut txn).await?;
        txn.commit().await?;

        // Same leading package, but the re-staged batch is shorter => reject.
        let second = staged(&user, 1, vec![kp], vec![]);
        let mut txn = pool.begin().await?;
        let result = second.stage(&mut txn).await;
        assert!(matches!(
            result,
            Err(StageKeyPackageError::MissingKeyPackage)
        ));
        Ok(())
    }

    async fn stage_in_own_transaction(
        pool: &PgPool,
        batch: &StagedKeyPackages,
    ) -> Result<(), StageKeyPackageError> {
        let mut txn = pool.begin().await?;
        batch.stage(&mut txn).await?;
        txn.commit().await?;
        Ok(())
    }

    #[sqlx::test]
    async fn stage_caps_unexpired_batches_per_user(pool: PgPool) -> anyhow::Result<()> {
        let user = store_random_user_record(&pool).await?;
        store_random_client_record(&pool, user.user_id).await?;
        let cap = usize::try_from(MAX_STAGED_BATCHES_PER_USER)?;
        let batches: Vec<_> = (0..=cap + 1)
            .map(|generation| {
                staged(
                    &user,
                    generation as u32,
                    vec![build_key_package(false)],
                    vec![],
                )
            })
            .collect();

        for batch in &batches[..cap] {
            stage_in_own_transaction(&pool, batch).await?;
        }
        let result = stage_in_own_transaction(&pool, &batches[cap]).await;
        assert!(matches!(result, Err(StageKeyPackageError::TooManyBatches)));
        // Re-staging an existing batch is not a new batch.
        stage_in_own_transaction(&pool, &batches[0]).await?;
        // Another user is not affected.
        let other = store_random_user_record(&pool).await?;
        let other_batch = staged(&other, 0, vec![build_key_package(false)], vec![]);
        stage_in_own_transaction(&pool, &other_batch).await?;

        // An expired batch frees its slot before it is deleted.
        sqlx::query!(
            "UPDATE qs_staged_key_package_batch SET created_at = $1
            WHERE user_id = $2 AND generation = 0",
            Utc::now() - Duration::hours(1),
            user.user_id as _,
        )
        .execute(&pool)
        .await?;
        stage_in_own_transaction(&pool, &batches[cap]).await?;
        let result = stage_in_own_transaction(&pool, &batches[cap + 1]).await;
        assert!(matches!(result, Err(StageKeyPackageError::TooManyBatches)));

        // A promoted batch frees its slot.
        let mut txn = pool.begin().await?;
        StagedKeyPackages::promote(&mut txn, &user.user_id, &batches[1].batch_id).await?;
        txn.commit().await?;
        stage_in_own_transaction(&pool, &batches[cap + 1]).await?;

        Ok(())
    }

    #[sqlx::test]
    async fn delete_expired_removes_old_batches_and_cascades(pool: PgPool) -> anyhow::Result<()> {
        let user = store_random_user_record(&pool).await?;

        let old = staged(
            &user,
            1,
            vec![build_key_package(false)],
            vec![build_apq_key_package(false)],
        );
        let fresh = staged(&user, 2, vec![build_key_package(false)], vec![]);

        let mut txn = pool.begin().await?;
        old.stage(&mut txn).await?;
        fresh.stage(&mut txn).await?;
        txn.commit().await?;

        // Backdate the "old" batch past the TTL.
        sqlx::query!(
            "UPDATE qs_staged_key_package_batch SET created_at = $1 WHERE generation = $2",
            Utc::now() - Duration::hours(1),
            old.batch_id.generation as i64,
        )
        .execute(&pool)
        .await?;

        StagedKeyPackages::delete_expired(&pool, Utc::now() - Duration::minutes(5)).await?;

        // Only the fresh batch and its single entry remain; old entries cascaded away.
        assert_eq!(counts(&pool).await?, (1, 1));
        Ok(())
    }

    /// Returns `(key_package_count, apq_key_package_count)` in the live tables.
    async fn live_counts(pool: &PgPool) -> anyhow::Result<(i64, i64)> {
        let plain = sqlx::query_scalar!("SELECT count(*) FROM key_package")
            .fetch_one(pool)
            .await?
            .unwrap_or(0);
        let apq = sqlx::query_scalar!("SELECT count(*) FROM apq_key_package")
            .fetch_one(pool)
            .await?
            .unwrap_or(0);
        Ok((plain, apq))
    }

    /// Stored rows of all live (plain) last-resort key packages.
    async fn live_last_resort(pool: &PgPool) -> anyhow::Result<Vec<Vec<u8>>> {
        Ok(
            sqlx::query_scalar!("SELECT key_package FROM key_package WHERE is_last_resort = true")
                .fetch_all(pool)
                .await?,
        )
    }

    async fn stage_and_promote(pool: &PgPool, batch: &StagedKeyPackages) -> anyhow::Result<()> {
        let mut txn = pool.begin().await?;
        batch.stage(&mut txn).await?;
        txn.commit().await?;

        let mut txn = pool.begin().await?;
        StagedKeyPackages::promote(&mut txn, &batch.user_id, &batch.batch_id).await?;
        txn.commit().await?;
        Ok(())
    }

    #[sqlx::test]
    async fn promote_populates_live_for_all_clients(pool: PgPool) -> anyhow::Result<()> {
        let user = store_random_user_record(&pool).await?;
        store_random_client_record(&pool, user.user_id).await?;
        store_random_client_record(&pool, user.user_id).await?;

        let batch = staged(
            &user,
            1,
            vec![build_key_package(false)],
            vec![build_apq_key_package(false)],
        );
        stage_and_promote(&pool, &batch).await?;

        // One plain + one APQ KP, hosted under the user.
        assert_eq!(live_counts(&pool).await?, (1, 1));
        // Staging consumed.
        assert_eq!(counts(&pool).await?, (0, 0));
        Ok(())
    }

    #[sqlx::test]
    async fn promoted_packages_are_servable(pool: PgPool) -> anyhow::Result<()> {
        let (user, friendship_token) = store_random_user_record_with_token(&pool).await?;
        store_random_client_record(&pool, user.user_id).await?;

        let key_package = build_key_package(false);
        let apq_key_package = build_apq_key_package(false);
        let batch = staged(
            &user,
            1,
            vec![key_package.clone()],
            vec![apq_key_package.clone()],
        );
        stage_and_promote(&pool, &batch).await?;

        // Promoted packages must round-trip through the same load path that
        // serves published packages.
        let loaded = queue_service::v1::KeyPackage::load_user_key_package(
            pool.acquire().await?.as_mut(),
            &friendship_token,
        )
        .await?;
        assert_eq!(loaded, key_package_proto(&key_package));

        let loaded = queue_service::v1::ApqKeyPackage::load_user_key_package(
            pool.acquire().await?.as_mut(),
            &friendship_token,
        )
        .await?;
        assert_eq!(loaded, apq_key_package_proto(&apq_key_package));

        Ok(())
    }

    #[sqlx::test]
    async fn promote_replaces_non_last_resort(pool: PgPool) -> anyhow::Result<()> {
        let user = store_random_user_record(&pool).await?;
        store_random_client_record(&pool, user.user_id).await?;

        let first = staged(
            &user,
            1,
            vec![build_key_package(false), build_key_package(false)],
            vec![],
        );
        stage_and_promote(&pool, &first).await?;
        assert_eq!(live_counts(&pool).await?, (2, 0));

        let second = staged(&user, 2, vec![build_key_package(false)], vec![]);
        stage_and_promote(&pool, &second).await?;

        // The two from `first` were replaced by the single one from `second`.
        assert_eq!(live_counts(&pool).await?, (1, 0));
        Ok(())
    }

    #[sqlx::test]
    async fn promote_keeps_last_resort_when_batch_has_none(pool: PgPool) -> anyhow::Result<()> {
        let user = store_random_user_record(&pool).await?;
        store_random_client_record(&pool, user.user_id).await?;

        // Batch 1 brings a non-last-resort and a last-resort.
        let first = staged(
            &user,
            1,
            vec![build_key_package(false), build_key_package(true)],
            vec![],
        );
        let lr_stored = first.key_packages[1].sealed.stored.clone();
        stage_and_promote(&pool, &first).await?;
        assert_eq!(live_counts(&pool).await?, (2, 0));

        // Batch 2 has no last-resort: it replaces the non-last-resort but keeps the last-resort.
        let second = staged(&user, 2, vec![build_key_package(false)], vec![]);
        stage_and_promote(&pool, &second).await?;

        // One fresh non-last-resort + the surviving last-resort from batch 1.
        assert_eq!(live_counts(&pool).await?, (2, 0));
        assert_eq!(live_last_resort(&pool).await?, vec![lr_stored]);
        Ok(())
    }

    #[sqlx::test]
    async fn promote_replaces_last_resort_when_batch_has_one(pool: PgPool) -> anyhow::Result<()> {
        let user = store_random_user_record(&pool).await?;
        store_random_client_record(&pool, user.user_id).await?;

        let first = staged(&user, 1, vec![build_key_package(true)], vec![]);
        stage_and_promote(&pool, &first).await?;

        let second = staged(&user, 2, vec![build_key_package(true)], vec![]);
        let new_lr_stored = second.key_packages[0].sealed.stored.clone();
        stage_and_promote(&pool, &second).await?;

        // Exactly one last-resort remains, and it's the one from batch 2.
        assert_eq!(live_counts(&pool).await?, (1, 0));
        assert_eq!(live_last_resort(&pool).await?, vec![new_lr_stored]);
        Ok(())
    }

    #[sqlx::test]
    async fn promote_missing_batch_is_noop(pool: PgPool) -> anyhow::Result<()> {
        let user = store_random_user_record(&pool).await?;
        store_random_client_record(&pool, user.user_id).await?;

        // No batch staged for this (epoch, leaf_index, generation): replayed/stale hint => no-op.
        let mut txn = pool.begin().await?;
        let batch_id = KeyPackageBatchId {
            epoch_id: EpochId::new(b"epoch-1".to_vec()),
            leaf_index: LeafNodeIndex::new(0),
            generation: 999,
        };
        StagedKeyPackages::promote(&mut txn, &user.user_id, &batch_id).await?;
        txn.commit().await?;

        assert_eq!(live_counts(&pool).await?, (0, 0));
        Ok(())
    }
}
