// SPDX-FileCopyrightText: 2023 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

use aircommon::{
    identifiers::QsClientId,
    messages::{
        FriendshipToken,
        client_qs::{EncryptionKeyResponse, KeyPackageParams},
    },
    virtual_client::KeyPackageBatchId,
};
use airprotos::queue_service::v1::{ApqKeyPackage, KeyPackage};
use apqmls::messages::ApqKeyPackageIn;
use mls_assist::{
    openmls::{
        key_packages::KeyPackageIn,
        prelude::{OpenMlsCrypto, OpenMlsProvider, ProtocolVersion},
    },
    openmls_rust_crypto::OpenMlsRustCrypto,
};

use crate::{
    errors::qs::{
        QsEncryptionKeyError, QsKeyPackageError, QsPublishKeyPackagesError, QsStageKeyPackagesError,
    },
    qs::{
        Qs,
        client_id_decryption_key::StorableClientIdDecryptionKey,
        key_package::{StorableKeyPackage, ValidatedKeyPackage},
        staged_key_package::{StagedKeyPackage, StagedKeyPackages},
        user_record::UserRecord,
    },
};

/// Why the QS rejects an uploaded key package.
#[derive(Debug, Clone, Copy)]
enum KeyPackageRejection {
    /// The bytes aren't a TLS-encoded key package.
    Tls,
    /// The key package fails OpenMLS validation.
    Invalid,
}

impl From<KeyPackageRejection> for QsPublishKeyPackagesError {
    fn from(rejection: KeyPackageRejection) -> Self {
        match rejection {
            KeyPackageRejection::Tls => Self::InvalidKeyPackageTls,
            KeyPackageRejection::Invalid => Self::InvalidKeyPackage,
        }
    }
}

impl From<KeyPackageRejection> for QsStageKeyPackagesError {
    fn from(rejection: KeyPackageRejection) -> Self {
        match rejection {
            KeyPackageRejection::Tls => Self::InvalidKeyPackageTls,
            KeyPackageRejection::Invalid => Self::InvalidKeyPackage,
        }
    }
}

/// Decodes and validates the MLS key package `received`.
fn validate_key_package(
    crypto: &impl OpenMlsCrypto,
    received: KeyPackage,
) -> Result<ValidatedKeyPackage<KeyPackage>, KeyPackageRejection> {
    let key_package_in = KeyPackageIn::try_from(&received).map_err(|_| KeyPackageRejection::Tls)?;
    let key_package = key_package_in
        .validate(crypto, ProtocolVersion::default())
        .map_err(|_| KeyPackageRejection::Invalid)?;
    Ok(ValidatedKeyPackage {
        is_last_resort: key_package.last_resort(),
        received,
    })
}

/// Decodes and validates the APQ key package `received`.
///
/// It is a last resort key package if both halves are.
fn validate_apq_key_package(
    crypto: &impl OpenMlsCrypto,
    received: ApqKeyPackage,
) -> Result<ValidatedKeyPackage<ApqKeyPackage>, KeyPackageRejection> {
    let key_package_in =
        ApqKeyPackageIn::try_from(&received).map_err(|_| KeyPackageRejection::Tls)?;
    let key_package = key_package_in
        .validate(crypto)
        .map_err(|_| KeyPackageRejection::Invalid)?;
    Ok(ValidatedKeyPackage {
        is_last_resort: key_package.t_key_package().last_resort()
            && key_package.pq_key_package().last_resort(),
        received,
    })
}

impl Qs {
    #[tracing::instrument(skip_all, err)]
    pub(crate) async fn qs_publish_key_packages(
        &self,
        sender: QsClientId,
        key_packages: Vec<KeyPackage>,
    ) -> Result<(), QsPublishKeyPackagesError> {
        let crypto = OpenMlsRustCrypto::default();
        let mut regular_key_packages = Vec::with_capacity(key_packages.len());
        let mut last_resort_key_package = None;
        for key_package in key_packages {
            let key_package = validate_key_package(crypto.crypto(), key_package)?;
            if key_package.is_last_resort {
                if last_resort_key_package.is_some() {
                    return Err(QsPublishKeyPackagesError::MultipleLastResortKeyPackages);
                }
                last_resort_key_package = Some(key_package.received);
            } else {
                regular_key_packages.push(key_package.received);
            }
        }

        let mut txn = self.db_pool.begin().await?;
        let owner = UserRecord::lock_active_owner_for_write(txn.as_mut(), &sender)
            .await?
            .ok_or(QsPublishKeyPackagesError::UnknownUser)?;
        if let Some(last_resort_key_package) = last_resort_key_package {
            last_resort_key_package
                .replace_last_resort(&mut txn, &owner)
                .await?;
        }
        KeyPackage::replace_multiple(&mut txn, &owner, &regular_key_packages).await?;
        txn.commit().await?;

        Ok(())
    }

    #[tracing::instrument(skip_all, err)]
    pub(crate) async fn qs_publish_apq_key_packages(
        &self,
        sender: QsClientId,
        key_packages: Vec<ApqKeyPackage>,
    ) -> Result<(), QsPublishKeyPackagesError> {
        let crypto = OpenMlsRustCrypto::default();
        let mut regular_key_packages = Vec::with_capacity(key_packages.len());
        let mut last_resort_key_package = None;
        for key_package in key_packages {
            let key_package = validate_apq_key_package(crypto.crypto(), key_package)?;
            if key_package.is_last_resort {
                if last_resort_key_package.is_some() {
                    return Err(QsPublishKeyPackagesError::MultipleLastResortKeyPackages);
                }
                last_resort_key_package = Some(key_package.received);
            } else {
                regular_key_packages.push(key_package.received);
            }
        }

        let mut txn = self.db_pool.begin().await?;

        let owner = UserRecord::lock_active_owner_for_write(txn.as_mut(), &sender)
            .await?
            .ok_or(QsPublishKeyPackagesError::UnknownUser)?;
        if let Some(last_resort_key_package) = last_resort_key_package {
            last_resort_key_package
                .replace_last_resort(&mut txn, &owner)
                .await?;
        }
        ApqKeyPackage::replace_multiple(&mut txn, &owner, &regular_key_packages).await?;
        txn.commit().await?;

        Ok(())
    }

    #[tracing::instrument(skip_all, err)]
    pub(crate) async fn qs_stage_key_packages(
        &self,
        client_id: QsClientId,
        batch_id: KeyPackageBatchId,
        key_packages: Vec<KeyPackage>,
        apq_key_packages: Vec<ApqKeyPackage>,
    ) -> Result<(), QsStageKeyPackagesError> {
        StagedKeyPackages::delete_expired_now(&self.db_pool).await;

        let crypto = OpenMlsRustCrypto::default();
        let key_packages = key_packages
            .into_iter()
            .map(|key_package| validate_key_package(crypto.crypto(), key_package))
            .collect::<Result<Vec<_>, _>>()?;
        let apq_key_packages = apq_key_packages
            .into_iter()
            .map(|key_package| validate_apq_key_package(crypto.crypto(), key_package))
            .collect::<Result<Vec<_>, _>>()?;

        if key_packages.is_empty() && apq_key_packages.is_empty() {
            return Err(QsStageKeyPackagesError::EmptyBatch);
        }

        let mut txn = self.db_pool.begin().await?;
        let owner = UserRecord::lock_active_owner_for_write(txn.as_mut(), &client_id)
            .await?
            .ok_or(QsStageKeyPackagesError::UnknownClient)?;

        let batch = StagedKeyPackages {
            user_id: owner.user_id,
            batch_id,
            key_packages: key_packages
                .iter()
                .map(|key_package| StagedKeyPackage::new(&owner, key_package))
                .collect::<Result<_, _>>()?,
            apq_key_packages: apq_key_packages
                .iter()
                .map(|key_package| StagedKeyPackage::new(&owner, key_package))
                .collect::<Result<_, _>>()?,
        };

        batch.stage(&mut txn).await?;
        txn.commit().await?;

        Ok(())
    }

    #[tracing::instrument(skip_all, err)]
    pub(crate) async fn qs_key_package(
        &self,
        params: KeyPackageParams,
    ) -> Result<KeyPackage, QsKeyPackageError> {
        let KeyPackageParams { sender } = params;

        let mut connection = self.db_pool.acquire().await.map_err(|error| {
            tracing::warn!(%error, "Failed to acquire connection");
            QsKeyPackageError::StorageError
        })?;

        KeyPackage::load_user_key_package(&mut connection, &sender)
            .await
            .map_err(|error| {
                tracing::warn!(%error, "Storage provider error");
                QsKeyPackageError::StorageError
            })
    }

    #[tracing::instrument(skip_all, err)]
    pub(crate) async fn qs_apq_key_package(
        &self,
        sender: FriendshipToken,
    ) -> Result<ApqKeyPackage, QsKeyPackageError> {
        let mut connection = self.db_pool.acquire().await.map_err(|error| {
            tracing::warn!(%error, "Failed to acquire connection");
            QsKeyPackageError::StorageError
        })?;

        ApqKeyPackage::load_user_key_package(&mut connection, &sender)
            .await
            .map_err(|error| {
                tracing::warn!(%error, "Storage provider error");
                QsKeyPackageError::StorageError
            })
    }

    /// Retrieve the client id encryption key of this QS
    #[tracing::instrument(skip_all, err)]
    pub(crate) async fn qs_encryption_key(
        &self,
    ) -> Result<EncryptionKeyResponse, QsEncryptionKeyError> {
        StorableClientIdDecryptionKey::load(&self.db_pool)
            .await
            .map_err(|error| {
                tracing::warn!(%error, "Failed to load client id decryption key");
                QsEncryptionKeyError::StorageError
            })?
            .map(|decryption_key| {
                let encryption_key = decryption_key.encryption_key().clone();
                EncryptionKeyResponse { encryption_key }
            })
            .ok_or(QsEncryptionKeyError::LibraryError)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use aircommon::{
        codec::PersistenceCodec, crypto::signatures::keys::QsUserVerifyingKey,
        messages::client_qs::UpdateUserRecordParams,
    };
    use airprotos::queue_service;
    use apqmls::messages::ApqKeyPackage;
    use mls_assist::openmls::{
        components::vc_derivation_info::EpochId,
        prelude::{KeyPackage, LeafNodeIndex},
    };
    use sqlx::{AssertSqlSafe, PgPool};
    use tls_codec::{DeserializeBytes, Serialize};

    use crate::qs::{
        client_api::tests::qs,
        client_record::persistence::tests::store_random_client_record,
        key_package::KeyPackageOwner,
        staged_key_package::{
            MAX_STAGED_BATCHES_PER_USER, StageKeyPackageError,
            tests::{build_apq_key_package, build_key_package},
        },
        user_record::persistence::tests::{
            count_rows, run_during_soft_delete, store_random_user_record,
            store_random_user_record_with_token,
        },
    };
    use crate::util::wait_for_lock_waiter;

    use super::*;

    pub(crate) fn key_package_proto(key_package: &KeyPackage) -> queue_service::v1::KeyPackage {
        queue_service::v1::KeyPackage {
            tls: key_package.tls_serialize_detached().unwrap(),
        }
    }

    pub(crate) fn apq_key_package_proto(
        key_package: &ApqKeyPackage,
    ) -> queue_service::v1::ApqKeyPackage {
        key_package.clone().try_into().unwrap()
    }

    fn apq_tls(key_package: &ApqKeyPackage) -> anyhow::Result<[Vec<u8>; 2]> {
        Ok([
            key_package.t_key_package().tls_serialize_detached()?,
            key_package.pq_key_package().tls_serialize_detached()?,
        ])
    }

    async fn fetch_key_package(qs: &Qs, token: &FriendshipToken) -> anyhow::Result<Vec<u8>> {
        let key_package = qs
            .qs_key_package(KeyPackageParams {
                sender: token.clone(),
            })
            .await?;
        Ok(key_package.tls)
    }

    async fn fetch_apq_key_package(
        qs: &Qs,
        token: &FriendshipToken,
    ) -> anyhow::Result<[Vec<u8>; 2]> {
        let key_package = qs.qs_apq_key_package(token.clone()).await?;
        Ok([
            key_package.t_key_package_tls,
            key_package.pq_key_package_tls,
        ])
    }

    fn batch_id(generation: u32) -> KeyPackageBatchId {
        KeyPackageBatchId {
            epoch_id: EpochId::new(b"epoch-1".to_vec()),
            leaf_index: LeafNodeIndex::new(0),
            generation,
        }
    }

    /// A stage waits for an uncommitted stage of the user and counts its batch.
    #[sqlx::test]
    async fn concurrent_stages_respect_the_batch_cap(pool: PgPool) -> anyhow::Result<()> {
        let qs = qs(&pool).await?;
        let user = store_random_user_record(&pool).await?;
        let client = store_random_client_record(&pool, user.user_id).await?;
        let cap = u32::try_from(MAX_STAGED_BATCHES_PER_USER)?;

        for generation in 0..cap - 1 {
            qs.qs_stage_key_packages(
                client.client_id,
                batch_id(generation),
                vec![key_package_proto(&build_key_package(false))],
                vec![],
            )
            .await?;
        }

        // The last allowed batch is staged but not committed yet. It holds
        // only the shared lock, so the test fails if the handler stops taking
        // the write lock.
        let mut txn = pool.begin().await?;
        UserRecord::lock_active_owner(txn.as_mut(), &client.client_id).await?;
        StagedKeyPackages {
            user_id: user.user_id,
            batch_id: batch_id(cap - 1),
            key_packages: vec![StagedKeyPackage {
                sealed: KeyPackageOwner::from(&user)
                    .seal(&key_package_proto(&build_key_package(false)))?,
                is_last_resort: false,
            }],
            apq_key_packages: vec![],
        }
        .stage(&mut txn)
        .await?;

        let client_id = client.client_id;
        let staged = tokio::spawn(async move {
            qs.qs_stage_key_packages(
                client_id,
                batch_id(cap),
                vec![key_package_proto(&build_key_package(false))],
                vec![],
            )
            .await
        });
        wait_for_lock_waiter(&pool).await?;
        txn.commit().await?;

        let result = staged.await?;
        assert!(
            matches!(
                result,
                Err(QsStageKeyPackagesError::Stage(
                    StageKeyPackageError::TooManyBatches
                ))
            ),
            "{result:?}"
        );
        let batches: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM qs_staged_key_package_batch WHERE user_id = $1",
        )
        .bind(user.user_id)
        .fetch_one(&pool)
        .await?;
        assert_eq!(batches, i64::from(cap));
        Ok(())
    }

    #[sqlx::test]
    async fn published_key_packages_are_fetched(pool: PgPool) -> anyhow::Result<()> {
        let qs = qs(&pool).await?;
        let (user, token) = store_random_user_record_with_token(&pool).await?;
        let client = store_random_client_record(&pool, user.user_id).await?;

        let key_package = build_key_package(false);
        let last_resort = build_key_package(true);
        qs.qs_publish_key_packages(
            client.client_id,
            vec![
                key_package_proto(&key_package),
                key_package_proto(&last_resort),
            ],
        )
        .await?;
        let apq_key_package = build_apq_key_package(false);
        let apq_last_resort = build_apq_key_package(true);
        qs.qs_publish_apq_key_packages(
            client.client_id,
            vec![
                apq_key_package_proto(&apq_key_package),
                apq_key_package_proto(&apq_last_resort),
            ],
        )
        .await?;

        // The non-last-resort key package is served once, then the last
        // resort one each time.
        assert_eq!(
            fetch_key_package(&qs, &token).await?,
            key_package.tls_serialize_detached()?
        );
        for _ in 0..2 {
            assert_eq!(
                fetch_key_package(&qs, &token).await?,
                last_resort.tls_serialize_detached()?
            );
        }
        assert_eq!(
            fetch_apq_key_package(&qs, &token).await?,
            apq_tls(&apq_key_package)?
        );
        for _ in 0..2 {
            assert_eq!(
                fetch_apq_key_package(&qs, &token).await?,
                apq_tls(&apq_last_resort)?
            );
        }
        Ok(())
    }

    #[sqlx::test]
    async fn staged_key_packages_are_fetched_after_promotion(pool: PgPool) -> anyhow::Result<()> {
        let qs = qs(&pool).await?;
        let (user, token) = store_random_user_record_with_token(&pool).await?;
        let client = store_random_client_record(&pool, user.user_id).await?;

        let key_package = build_key_package(false);
        let apq_key_package = build_apq_key_package(true);
        for _ in 0..2 {
            qs.qs_stage_key_packages(
                client.client_id,
                batch_id(1),
                vec![key_package_proto(&key_package)],
                vec![apq_key_package_proto(&apq_key_package)],
            )
            .await?;
        }

        let result = qs
            .qs_stage_key_packages(
                client.client_id,
                batch_id(1),
                vec![key_package_proto(&build_key_package(false))],
                vec![apq_key_package_proto(&apq_key_package)],
            )
            .await;
        assert!(
            matches!(
                result,
                Err(QsStageKeyPackagesError::Stage(
                    StageKeyPackageError::KeyPackageMismatch
                ))
            ),
            "{result:?}"
        );

        let mut txn = pool.begin().await?;
        StagedKeyPackages::promote(&mut txn, &user.user_id, &batch_id(1)).await?;
        txn.commit().await?;

        assert_eq!(
            fetch_key_package(&qs, &token).await?,
            key_package.tls_serialize_detached()?
        );
        assert_eq!(
            fetch_apq_key_package(&qs, &token).await?,
            apq_tls(&apq_key_package)?
        );
        Ok(())
    }

    #[sqlx::test]
    async fn token_change_deletes_key_packages(pool: PgPool) -> anyhow::Result<()> {
        let qs = qs(&pool).await?;
        let (user, old_token) = store_random_user_record_with_token(&pool).await?;
        let client = store_random_client_record(&pool, user.user_id).await?;
        let other = store_random_user_record(&pool).await?;
        let other_client = store_random_client_record(&pool, other.user_id).await?;

        for client_id in [client.client_id, other_client.client_id] {
            qs.qs_publish_key_packages(
                client_id,
                vec![
                    key_package_proto(&build_key_package(false)),
                    key_package_proto(&build_key_package(true)),
                ],
            )
            .await?;
            qs.qs_publish_apq_key_packages(
                client_id,
                vec![apq_key_package_proto(&build_apq_key_package(true))],
            )
            .await?;
            qs.qs_stage_key_packages(
                client_id,
                batch_id(1),
                vec![key_package_proto(&build_key_package(false))],
                vec![],
            )
            .await?;
        }

        let new_token = FriendshipToken::random()?;
        qs.qs_update_user_record(UpdateUserRecordParams {
            sender: user.user_id,
            user_record_auth_key: QsUserVerifyingKey::new_for_test(b"some_key".to_vec()),
            friendship_token: new_token.clone(),
        })
        .await?;

        for table in [
            "key_package",
            "apq_key_package",
            "qs_staged_key_package_batch",
        ] {
            assert_eq!(count_rows(&pool, table, user.user_id).await?, 0, "{table}");
        }
        assert_eq!(count_rows(&pool, "key_package", other.user_id).await?, 2);
        assert_eq!(
            count_rows(&pool, "apq_key_package", other.user_id).await?,
            1
        );
        assert_eq!(
            count_rows(&pool, "qs_staged_key_package_batch", other.user_id).await?,
            1
        );
        assert!(fetch_key_package(&qs, &old_token).await.is_err());

        let key_package = build_key_package(true);
        qs.qs_publish_key_packages(client.client_id, vec![key_package_proto(&key_package)])
            .await?;
        assert_eq!(
            fetch_key_package(&qs, &new_token).await?,
            key_package.tls_serialize_detached()?
        );
        assert!(fetch_key_package(&qs, &old_token).await.is_err());
        Ok(())
    }

    #[sqlx::test]
    async fn update_with_same_token_keeps_key_packages(pool: PgPool) -> anyhow::Result<()> {
        let qs = qs(&pool).await?;
        let (user, token) = store_random_user_record_with_token(&pool).await?;
        let client = store_random_client_record(&pool, user.user_id).await?;
        let key_package = build_key_package(true);
        qs.qs_publish_key_packages(client.client_id, vec![key_package_proto(&key_package)])
            .await?;

        qs.qs_update_user_record(UpdateUserRecordParams {
            sender: user.user_id,
            user_record_auth_key: QsUserVerifyingKey::new_for_test(b"some_other_key".to_vec()),
            friendship_token: token.clone(),
        })
        .await?;

        assert_eq!(
            fetch_key_package(&qs, &token).await?,
            key_package.tls_serialize_detached()?
        );
        Ok(())
    }

    #[sqlx::test]
    async fn stored_rows_hold_no_key_packages_or_tokens(pool: PgPool) -> anyhow::Result<()> {
        let qs = qs(&pool).await?;
        let (user, token) = store_random_user_record_with_token(&pool).await?;
        let client = store_random_client_record(&pool, user.user_id).await?;

        let key_package = build_key_package(true);
        let apq_key_package = build_apq_key_package(true);
        let staged_key_package = build_key_package(false);
        let staged_apq_key_package = build_apq_key_package(false);
        qs.qs_publish_key_packages(client.client_id, vec![key_package_proto(&key_package)])
            .await?;
        qs.qs_publish_apq_key_packages(
            client.client_id,
            vec![apq_key_package_proto(&apq_key_package)],
        )
        .await?;
        qs.qs_stage_key_packages(
            client.client_id,
            batch_id(1),
            vec![key_package_proto(&staged_key_package)],
            vec![apq_key_package_proto(&staged_apq_key_package)],
        )
        .await?;

        let mut plaintexts = vec![
            key_package.tls_serialize_detached()?,
            staged_key_package.tls_serialize_detached()?,
        ];
        plaintexts.extend(apq_tls(&apq_key_package)?);
        plaintexts.extend(apq_tls(&staged_apq_key_package)?);

        let mut rows: Vec<Vec<u8>> = Vec::new();
        for table in ["key_package", "apq_key_package", "qs_staged_key_package"] {
            let stored: Vec<Vec<u8>> =
                sqlx::query_scalar(AssertSqlSafe(format!("SELECT key_package FROM {table}")))
                    .fetch_all(&pool)
                    .await?;
            rows.extend(stored);
        }
        assert_eq!(rows.len(), 4);
        for row in &rows {
            assert!(KeyPackageIn::tls_deserialize_exact_bytes(row).is_err());
            assert!(PersistenceCodec::from_slice::<KeyPackage>(row).is_err());
            for plaintext in &plaintexts {
                assert!(!contains(row, plaintext));
            }
        }

        let plaintext_tokens: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM qs_user_record WHERE friendship_token IS NOT NULL",
        )
        .fetch_one(&pool)
        .await?;
        assert_eq!(plaintext_tokens, 0);
        let stored_id: Vec<u8> =
            sqlx::query_scalar("SELECT friendship_token_id FROM qs_user_record WHERE user_id = $1")
                .bind(user.user_id)
                .fetch_one(&pool)
                .await?;
        assert_ne!(stored_id, token.token());
        Ok(())
    }

    fn contains(haystack: &[u8], needle: &[u8]) -> bool {
        haystack
            .windows(needle.len())
            .any(|window| window == needle)
    }

    #[sqlx::test]
    async fn publish_rejects_several_last_resort_packages(pool: PgPool) -> anyhow::Result<()> {
        let qs = qs(&pool).await?;
        let user = store_random_user_record(&pool).await?;
        let client = store_random_client_record(&pool, user.user_id).await?;

        let result = qs
            .qs_publish_key_packages(
                client.client_id,
                vec![
                    key_package_proto(&build_key_package(true)),
                    key_package_proto(&build_key_package(true)),
                ],
            )
            .await;
        let error = result.unwrap_err();
        assert!(
            matches!(
                error,
                QsPublishKeyPackagesError::MultipleLastResortKeyPackages
            ),
            "{error:?}"
        );

        let result = qs
            .qs_publish_apq_key_packages(
                client.client_id,
                vec![
                    apq_key_package_proto(&build_apq_key_package(true)),
                    apq_key_package_proto(&build_apq_key_package(true)),
                ],
            )
            .await;
        let error = result.unwrap_err();
        assert!(
            matches!(
                error,
                QsPublishKeyPackagesError::MultipleLastResortKeyPackages
            ),
            "{error:?}"
        );

        let stored: i64 = sqlx::query_scalar("SELECT count(*) FROM key_package")
            .fetch_one(&pool)
            .await?;
        assert_eq!(stored, 0);
        Ok(())
    }

    #[sqlx::test]
    async fn publish_waits_for_soft_delete(pool: PgPool) -> anyhow::Result<()> {
        let qs = qs(&pool).await?;
        let user = store_random_user_record(&pool).await?;
        let client = store_random_client_record(&pool, user.user_id).await?;

        let sender = client.client_id;
        let published = run_during_soft_delete(&pool, user.user_id, async move {
            qs.qs_publish_key_packages(sender, Vec::new()).await
        })
        .await?;

        assert!(matches!(
            published,
            Err(QsPublishKeyPackagesError::UnknownUser)
        ));

        Ok(())
    }
}
