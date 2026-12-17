// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Converts user records that still hold a plaintext friendship token, and
//! their key packages, to the sealed storage format.
//!
//! A background sweep converts all such users, and requests convert the user
//! they touch first.
//!
//! Temporary: remove this module together with the
//! `qs_user_record.friendship_token` column.

use std::{
    collections::BTreeSet,
    time::{Duration, Instant},
};

use aircommon::{
    codec::{self, PersistenceCodec},
    identifiers::QsUserId,
    messages::FriendshipToken,
};
use airprotos::queue_service::v1::{ApqKeyPackage, KeyPackage};
use mls_assist::openmls::{key_packages::KeyPackageIn, prelude::KeyPackage as MlsKeyPackage};
use sqlx::{AssertSqlSafe, PgConnection, PgPool, query, query_as, query_scalar};
use tls_codec::{DeserializeBytes, Serialize as _};
use tracing::{error, info, warn};
use uuid::Uuid;

use crate::qs::{
    friendship_token_keys::FriendshipTokenKeys,
    key_package::{
        ApqKeyPackageParts, KeyPackageKind, KeyPackagePlaintext, KeyPackageStorageError,
        SealedKeyPackage, StorableKeyPackage,
    },
};

/// Shortest wait before the sweep tries again.
const RETRY_DELAY: Duration = Duration::from_secs(5);

/// Longest wait after a pass that left only failed users.
const MAX_RETRY_DELAY: Duration = Duration::from_secs(10 * 60);

/// How often the sweep logs its progress
const PROGRESS_INTERVAL: Duration = Duration::from_secs(60);

/// What a sweep changed.
#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct BackfillSummary {
    /// User records whose friendship token was replaced by its derived keys
    users: u64,
    /// Key package rows sealed in place
    sealed_rows: u64,
    /// Key package rows deleted because they don't parse in the legacy format
    deleted_rows: u64,
}

/// Converts every user record that still holds a plaintext friendship token.
pub(super) async fn sweep(pool: PgPool) -> BackfillSummary {
    let pending = count_plaintext_token_holders(&pool).await;
    if let Some(pending) = pending
        && pending > 0
    {
        info!(
            remaining_users = pending,
            "Starting to seal key packages of users with a plaintext friendship token"
        );
    }

    let mut summary = BackfillSummary::default();
    // Users whose conversion failed in the current pass, so that one failing
    // user doesn't keep the sweep from the others
    let mut failed = Vec::new();
    let mut failed_pass_delay = RETRY_DELAY;
    let mut last_progress = Instant::now();
    loop {
        match sweep_step(&pool, &failed, &mut summary).await {
            Ok(SweepStep::Converted) => failed_pass_delay = RETRY_DELAY,
            // Every user left is locked by a request that converts it.
            Ok(SweepStep::Waiting) if failed.is_empty() => {
                tokio::time::sleep(RETRY_DELAY).await;
            }
            // Every user left failed in this pass or is locked.
            Ok(SweepStep::Waiting) => {
                failed.clear();
                tokio::time::sleep(failed_pass_delay).await;
                failed_pass_delay = (failed_pass_delay * 2).min(MAX_RETRY_DELAY);
            }
            Ok(SweepStep::Done) => break,
            Err(SweepError::Conversion { user_id, source }) => {
                error!(
                    %user_id,
                    error = %source,
                    "Failed to convert a user with a plaintext friendship token, retrying later"
                );
                failed.push(user_id);
            }
            Err(SweepError::Lookup(error)) => {
                error!(
                    %error,
                    "Failed to look up users with a plaintext friendship token, retrying later"
                );
                tokio::time::sleep(RETRY_DELAY).await;
            }
        }
        if last_progress.elapsed() >= PROGRESS_INTERVAL {
            let remaining = count_plaintext_token_holders(&pool).await;
            info!(
                converted_users = summary.users,
                remaining_users = remaining,
                sealed_rows = summary.sealed_rows,
                deleted_rows = summary.deleted_rows,
                "Sealing key packages of users with a plaintext friendship token"
            );
            last_progress = Instant::now();
        }
    }

    // Requests may have converted all users the sweep started with, so log
    // the end even if the sweep converted none itself.
    if pending != Some(0) {
        info!(
            converted_users = summary.users,
            remaining_users = 0,
            sealed_rows = summary.sealed_rows,
            deleted_rows = summary.deleted_rows,
            "No user holds a plaintext friendship token anymore"
        );
    }
    summary
}

/// Counts the user records that hold a plaintext friendship token.
///
/// Logs a warning and returns `None` if counting fails.
async fn count_plaintext_token_holders(pool: &PgPool) -> Option<i64> {
    query_scalar("SELECT count(*) FROM qs_user_record WHERE friendship_token IS NOT NULL")
        .fetch_one(pool)
        .await
        .inspect_err(|error| {
            warn!(
                %error,
                "Failed to count users with a plaintext friendship token"
            );
        })
        .ok()
}

/// Converts the user record of `user_id` if it holds a plaintext token.
///
/// Returns the keys it stored, or `None` without changing anything otherwise.
/// Locks a record it converts `FOR UPDATE` until the end of the transaction.
/// Fails on database errors and if deriving keys or sealing fails.
pub(super) async fn convert_if_legacy(
    connection: &mut PgConnection,
    user_id: QsUserId,
) -> Result<Option<FriendshipTokenKeys>, KeyPackageStorageError> {
    let user = query_as::<_, LegacyUser>(
        "SELECT user_id, friendship_token
        FROM qs_user_record
        WHERE user_id = $1 AND friendship_token IS NOT NULL
        FOR UPDATE",
    )
    .bind(user_id)
    .fetch_optional(&mut *connection)
    .await?;
    let Some(user) = user else {
        return Ok(None);
    };
    let keys = convert_user(connection, user, &mut BackfillSummary::default()).await?;
    Ok(Some(keys))
}

/// Converts the active user record that holds `friendship_token` in plaintext.
///
/// Does nothing if there is none. Locks a record it converts `FOR UPDATE`
/// until the end of the transaction. Fails on database errors and if deriving
/// keys or sealing fails.
pub(super) async fn convert_token_holder(
    connection: &mut PgConnection,
    friendship_token: &FriendshipToken,
) -> Result<(), KeyPackageStorageError> {
    let user_id: Option<QsUserId> = query_scalar(
        "SELECT user_id FROM qs_user_record
        WHERE friendship_token = $1 AND deleted_at IS NULL",
    )
    .bind(friendship_token)
    .fetch_optional(&mut *connection)
    .await?;
    if let Some(user_id) = user_id {
        convert_if_legacy(connection, user_id).await?;
    }
    Ok(())
}

/// Fails if another user holds `friendship_token` in plaintext.
pub(super) async fn ensure_no_plaintext_holder(
    connection: &mut PgConnection,
    friendship_token: &FriendshipToken,
    user_id: QsUserId,
) -> Result<(), KeyPackageStorageError> {
    let holder: Option<QsUserId> = query_scalar(
        "SELECT user_id FROM qs_user_record
        WHERE friendship_token = $1 AND user_id <> $2",
    )
    .bind(friendship_token)
    .bind(user_id)
    .fetch_optional(connection)
    .await?;
    match holder {
        Some(holder) => Err(KeyPackageStorageError::FriendshipTokenHeldInPlaintext { holder }),
        None => Ok(()),
    }
}

#[derive(Debug)]
enum SweepStep {
    /// A user was converted.
    Converted,
    /// Every user left to convert is locked or failed in the current pass.
    Waiting,
    /// No user is left to convert.
    Done,
}

enum SweepError {
    /// Selecting the next user to convert failed.
    Lookup(sqlx::Error),
    /// Converting the selected user failed.
    Conversion {
        user_id: Uuid,
        source: KeyPackageStorageError,
    },
}

/// Converts the next user that still holds a plaintext friendship token.
///
/// Skips users locked by another transaction and users in `skipped`. Adds the
/// changes to `summary`.
async fn sweep_step(
    pool: &PgPool,
    skipped: &[Uuid],
    summary: &mut BackfillSummary,
) -> Result<SweepStep, SweepError> {
    let mut txn = pool.begin().await.map_err(SweepError::Lookup)?;
    let Some(user) = lock_next_legacy_user(txn.as_mut(), skipped)
        .await
        .map_err(SweepError::Lookup)?
    else {
        let is_any_left: bool = query_scalar(
            "SELECT EXISTS (SELECT 1 FROM qs_user_record WHERE friendship_token IS NOT NULL)",
        )
        .fetch_one(txn.as_mut())
        .await
        .map_err(SweepError::Lookup)?;
        return Ok(if is_any_left {
            SweepStep::Waiting
        } else {
            SweepStep::Done
        });
    };

    let user_id = user.user_id;
    let with_user = |source: KeyPackageStorageError| SweepError::Conversion { user_id, source };
    let mut converted = BackfillSummary::default();
    convert_user(txn.as_mut(), user, &mut converted)
        .await
        .map_err(with_user)?;
    txn.commit()
        .await
        .map_err(|error| with_user(error.into()))?;

    summary.users += 1;
    summary.sealed_rows += converted.sealed_rows;
    summary.deleted_rows += converted.deleted_rows;
    Ok(SweepStep::Converted)
}

/// Locks the next user record that holds a plaintext friendship token.
///
/// Takes a `FOR UPDATE` lock and skips records in `skipped` and records locked
/// by other transactions.
async fn lock_next_legacy_user(
    connection: &mut PgConnection,
    skipped: &[Uuid],
) -> sqlx::Result<Option<LegacyUser>> {
    query_as(
        "SELECT user_id, friendship_token
        FROM qs_user_record
        WHERE friendship_token IS NOT NULL AND user_id <> ALL($1)
        LIMIT 1
        FOR UPDATE SKIP LOCKED",
    )
    .bind(skipped)
    .fetch_optional(connection)
    .await
}

#[derive(sqlx::FromRow)]
struct LegacyUser {
    user_id: Uuid,
    friendship_token: FriendshipToken,
}

#[derive(sqlx::FromRow)]
struct LiveRow {
    id: i32,
    key_package: Vec<u8>,
}

#[derive(sqlx::FromRow)]
struct StagedRow {
    id: i32,
    batch_id: i32,
    key_package: Vec<u8>,
    is_apq: bool,
}

/// Converts a user record that holds a plaintext friendship token.
///
/// The caller must hold the user record's `FOR UPDATE` lock.
async fn convert_user(
    connection: &mut PgConnection,
    user: LegacyUser,
    summary: &mut BackfillSummary,
) -> Result<FriendshipTokenKeys, KeyPackageStorageError> {
    let user_id = user.user_id;
    let keys = FriendshipTokenKeys::derive(&user.friendship_token)?;

    convert_live_rows::<KeyPackage>(connection, user_id, &keys, summary).await?;
    convert_live_rows::<ApqKeyPackage>(connection, user_id, &keys, summary).await?;
    convert_staged_rows(connection, user_id, &keys, summary).await?;

    query(
        "UPDATE qs_user_record
        SET friendship_token_id = $2, key_package_public_key = $3, friendship_token = NULL
        WHERE user_id = $1",
    )
    .bind(user_id)
    .bind(&keys.id)
    .bind(&keys.encryption_key)
    .execute(&mut *connection)
    .await?;

    Ok(keys)
}

/// Seals the user's rows in `K`'s table.
///
/// Deletes rows that don't parse in the legacy format.
async fn convert_live_rows<K: StorableKeyPackage>(
    connection: &mut PgConnection,
    user_id: Uuid,
    keys: &FriendshipTokenKeys,
    summary: &mut BackfillSummary,
) -> Result<(), KeyPackageStorageError> {
    let table = K::TABLE_NAME;
    let rows = query_as::<_, LiveRow>(AssertSqlSafe(format!(
        "SELECT id, key_package FROM {table} WHERE user_id = $1"
    )))
    .bind(user_id)
    .fetch_all(&mut *connection)
    .await?;

    let mut sealed_ids = Vec::new();
    let mut sealed_key_packages = Vec::new();
    let mut corrupt_ids = Vec::new();
    for row in rows {
        match legacy_plaintext(K::KIND, &row.key_package) {
            Ok(plaintext) => {
                sealed_ids.push(row.id);
                sealed_key_packages.push(seal(&plaintext, keys).await?.stored);
            }
            Err(error) => {
                warn!(
                    %user_id,
                    table,
                    row_id = row.id,
                    %error,
                    "Deleting key package that doesn't parse in the legacy format"
                );
                corrupt_ids.push(row.id);
            }
        }
    }

    query(AssertSqlSafe(format!(
        "UPDATE {table} AS t
        SET key_package = u.key_package
        FROM UNNEST($1::int4[], $2::bytea[]) AS u(id, key_package)
        WHERE t.id = u.id"
    )))
    .bind(&sealed_ids)
    .bind(&sealed_key_packages)
    .execute(&mut *connection)
    .await?;

    query(AssertSqlSafe(format!(
        "DELETE FROM {table} WHERE id = ANY($1)"
    )))
    .bind(&corrupt_ids)
    .execute(&mut *connection)
    .await?;

    summary.sealed_rows += sealed_ids.len() as u64;
    summary.deleted_rows += corrupt_ids.len() as u64;
    Ok(())
}

/// Seals the user's staged key packages and fills their plaintext hashes.
async fn convert_staged_rows(
    connection: &mut PgConnection,
    user_id: Uuid,
    keys: &FriendshipTokenKeys,
    summary: &mut BackfillSummary,
) -> Result<(), KeyPackageStorageError> {
    let rows = query_as::<_, StagedRow>(
        "SELECT s.id, s.batch_id, s.key_package, s.is_apq
        FROM qs_staged_key_package s
        INNER JOIN qs_staged_key_package_batch b ON b.id = s.batch_id
        WHERE b.user_id = $1",
    )
    .bind(user_id)
    .fetch_all(&mut *connection)
    .await?;

    let mut parsed = Vec::with_capacity(rows.len());
    let mut corrupt_batches = BTreeSet::new();
    for row in &rows {
        let kind = if row.is_apq {
            KeyPackageKind::Apq
        } else {
            KeyPackageKind::Mls
        };
        match legacy_plaintext(kind, &row.key_package) {
            Ok(plaintext) => parsed.push((row, plaintext)),
            Err(error) => {
                warn!(
                    %user_id,
                    table = "qs_staged_key_package",
                    row_id = row.id,
                    batch_id = row.batch_id,
                    %error,
                    "Deleting staged key package batch with a key package that doesn't parse in \
                    the legacy format"
                );
                corrupt_batches.insert(row.batch_id);
            }
        }
    }

    let mut sealed_ids = Vec::new();
    let mut sealed_key_packages = Vec::new();
    let mut hashes = Vec::new();
    for (row, plaintext) in parsed {
        if corrupt_batches.contains(&row.batch_id) {
            continue;
        }
        let sealed = seal(&plaintext, keys).await?;
        sealed_ids.push(row.id);
        sealed_key_packages.push(sealed.stored);
        hashes.push(sealed.plaintext_hash.to_vec());
    }

    query(
        "UPDATE qs_staged_key_package AS s
        SET key_package = u.key_package, key_package_hash = u.key_package_hash
        FROM UNNEST($1::int4[], $2::bytea[], $3::bytea[]) AS u(id, key_package, key_package_hash)
        WHERE s.id = u.id",
    )
    .bind(&sealed_ids)
    .bind(&sealed_key_packages)
    .bind(&hashes)
    .execute(&mut *connection)
    .await?;

    let corrupt_batches: Vec<i32> = corrupt_batches.into_iter().collect();
    query("DELETE FROM qs_staged_key_package_batch WHERE id = ANY($1)")
        .bind(&corrupt_batches)
        .execute(&mut *connection)
        .await?;

    summary.sealed_rows += sealed_ids.len() as u64;
    summary.deleted_rows += (rows.len() - sealed_ids.len()) as u64;
    Ok(())
}

/// Seals `plaintext`, then yields to the runtime.
async fn seal(
    plaintext: &KeyPackagePlaintext,
    keys: &FriendshipTokenKeys,
) -> Result<SealedKeyPackage, KeyPackageStorageError> {
    let sealed = SealedKeyPackage::seal(plaintext, &keys.id, &keys.encryption_key)?;
    tokio::task::yield_now().await;
    Ok(sealed)
}

#[derive(Debug, thiserror::Error)]
enum LegacyFormatError {
    #[error("not a PersistenceCodec-encoded key package: {0}")]
    Codec(#[from] codec::Error),
    #[error("not TLS-encoded key packages: {0}")]
    Tls(#[from] tls_codec::Error),
}

/// Decodes a key package row of `kind` in the legacy, unsealed format.
fn legacy_plaintext(
    kind: KeyPackageKind,
    stored: &[u8],
) -> Result<KeyPackagePlaintext, LegacyFormatError> {
    match kind {
        KeyPackageKind::Mls => {
            let key_package: MlsKeyPackage = PersistenceCodec::from_slice(stored)?;
            Ok(KeyPackagePlaintext::Mls(
                key_package.tls_serialize_detached()?,
            ))
        }
        KeyPackageKind::Apq => {
            // The row holds the TLS encodings of both halves, concatenated.
            let (_, pq_key_package) = KeyPackageIn::tls_deserialize_bytes(stored)?;
            KeyPackageIn::tls_deserialize_exact_bytes(pq_key_package)?;
            let (t_key_package, pq_key_package) =
                stored.split_at(stored.len() - pq_key_package.len());
            Ok(KeyPackagePlaintext::Apq(ApqKeyPackageParts {
                t_key_package: t_key_package.to_vec(),
                pq_key_package: pq_key_package.to_vec(),
            }))
        }
    }
}

#[cfg(test)]
mod tests {
    use aircommon::{
        crypto::{
            RatchetEncryptionKey,
            kdf::keys::RatchetSecret,
            signatures::keys::{QsClientVerifyingKey, QsUserVerifyingKey},
        },
        messages::client_qs::{CreateUserRecordParams, KeyPackageParams, UpdateUserRecordParams},
        virtual_client::KeyPackageBatchId,
    };
    use airprotos::queue_service;
    use apqmls::messages::ApqKeyPackage;
    use mls_assist::openmls::{
        components::vc_derivation_info::EpochId,
        prelude::{KeyPackage, LeafNodeIndex},
    };
    use tokio_util::sync::CancellationToken;

    use crate::{
        air_service::BackendService,
        errors::qs::{QsCreateUserError, QsStageKeyPackagesError, QsUpdateUserError},
        qs::{
            Qs,
            client_api::{
                key_packages::tests::{apq_key_package_proto, key_package_proto},
                tests::qs,
            },
            client_record::persistence::tests::store_random_client_record,
            friendship_token_keys::{FriendshipTokenId, KeyPackageEncryptionKey},
            key_package::KeyPackageOwner,
            staged_key_package::{
                StageKeyPackageError, StagedKeyPackage, StagedKeyPackages,
                tests::{
                    build_apq_key_package, build_key_package, validated_apq_key_package,
                    validated_key_package,
                },
            },
            user_record::{
                UserRecord,
                persistence::tests::{
                    store_random_user_record, store_random_user_record_with_token,
                },
            },
        },
        util::wait_for_lock_waiter,
        version::VersionPolicy,
    };

    use super::*;

    const EPOCH_ID: &[u8] = b"epoch-1";

    async fn insert_legacy_user(pool: &PgPool) -> anyhow::Result<(Uuid, FriendshipToken)> {
        let user_id = Uuid::new_v4();
        let token = FriendshipToken::random()?;
        query(
            "INSERT INTO qs_user_record (user_id, verifying_key, friendship_token)
            VALUES ($1, 'verifying key', $2)",
        )
        .bind(user_id)
        .bind(token.token())
        .execute(pool)
        .await?;
        Ok((user_id, token))
    }

    fn legacy_mls(key_package: &KeyPackage) -> Vec<u8> {
        PersistenceCodec::to_vec(key_package).unwrap()
    }

    fn legacy_apq(key_package: &ApqKeyPackage) -> Vec<u8> {
        [
            key_package
                .t_key_package()
                .tls_serialize_detached()
                .unwrap(),
            key_package
                .pq_key_package()
                .tls_serialize_detached()
                .unwrap(),
        ]
        .concat()
    }

    async fn insert_live(
        pool: &PgPool,
        table: &str,
        user_id: Uuid,
        key_package: &[u8],
        is_last_resort: bool,
    ) -> anyhow::Result<()> {
        query(AssertSqlSafe(format!(
            "INSERT INTO {table} (user_id, key_package, is_last_resort) VALUES ($1, $2, $3)"
        )))
        .bind(user_id)
        .bind(key_package)
        .bind(is_last_resort)
        .execute(pool)
        .await?;
        Ok(())
    }

    struct LegacyStagedRow {
        key_package: Vec<u8>,
        is_apq: bool,
    }

    async fn insert_staged_batch(
        pool: &PgPool,
        user_id: Uuid,
        generation: i64,
        rows: &[LegacyStagedRow],
    ) -> anyhow::Result<i32> {
        let batch_id: i32 = sqlx::query_scalar(
            "INSERT INTO qs_staged_key_package_batch (user_id, epoch_id, leaf_index, generation)
            VALUES ($1, $2, 0, $3)
            RETURNING id",
        )
        .bind(user_id)
        .bind(EPOCH_ID)
        .bind(generation)
        .fetch_one(pool)
        .await?;
        for row in rows {
            query(
                "INSERT INTO qs_staged_key_package (batch_id, key_package, is_last_resort, is_apq)
                VALUES ($1, $2, FALSE, $3)",
            )
            .bind(batch_id)
            .bind(&row.key_package)
            .bind(row.is_apq)
            .execute(pool)
            .await?;
        }
        Ok(batch_id)
    }

    struct LegacyUserFixture {
        user_id: Uuid,
        token: FriendshipToken,
        key_package: KeyPackage,
        last_resort_key_package: KeyPackage,
        apq_key_package: ApqKeyPackage,
        last_resort_apq_key_package: ApqKeyPackage,
        staged_key_package: KeyPackage,
        staged_apq_key_package: ApqKeyPackage,
    }

    /// Seeds a legacy user with live and staged key packages.
    ///
    /// Each live table gets one regular and one last resort key package. The
    /// staged batch (generation 1) gets one MLS and one APQ key package.
    async fn seed_legacy_user(pool: &PgPool) -> anyhow::Result<LegacyUserFixture> {
        let (user_id, token) = insert_legacy_user(pool).await?;
        let fixture = LegacyUserFixture {
            user_id,
            token,
            key_package: build_key_package(false),
            last_resort_key_package: build_key_package(true),
            apq_key_package: build_apq_key_package(false),
            last_resort_apq_key_package: build_apq_key_package(true),
            staged_key_package: build_key_package(false),
            staged_apq_key_package: build_apq_key_package(false),
        };

        insert_live(
            pool,
            "key_package",
            user_id,
            &legacy_mls(&fixture.key_package),
            false,
        )
        .await?;
        insert_live(
            pool,
            "key_package",
            user_id,
            &legacy_mls(&fixture.last_resort_key_package),
            true,
        )
        .await?;
        insert_live(
            pool,
            "apq_key_package",
            user_id,
            &legacy_apq(&fixture.apq_key_package),
            false,
        )
        .await?;
        insert_live(
            pool,
            "apq_key_package",
            user_id,
            &legacy_apq(&fixture.last_resort_apq_key_package),
            true,
        )
        .await?;
        insert_staged_batch(
            pool,
            user_id,
            1,
            &[
                LegacyStagedRow {
                    key_package: legacy_mls(&fixture.staged_key_package),
                    is_apq: false,
                },
                LegacyStagedRow {
                    key_package: legacy_apq(&fixture.staged_apq_key_package),
                    is_apq: true,
                },
            ],
        )
        .await?;

        Ok(fixture)
    }

    #[derive(Debug, PartialEq, Eq, sqlx::FromRow)]
    struct UserColumns {
        user_id: Uuid,
        friendship_token: Option<Vec<u8>>,
        friendship_token_id: Option<Vec<u8>>,
        key_package_public_key: Option<Vec<u8>>,
    }

    /// All key package and user record bytes the backfill may touch.
    ///
    /// Rows are ordered by row id.
    #[derive(Debug, PartialEq, Eq)]
    struct Snapshot {
        users: Vec<UserColumns>,
        key_packages: Vec<(i32, Vec<u8>)>,
        apq_key_packages: Vec<(i32, Vec<u8>)>,
        staged: Vec<(i32, Vec<u8>, Option<Vec<u8>>)>,
    }

    async fn snapshot(pool: &PgPool) -> anyhow::Result<Snapshot> {
        Ok(Snapshot {
            users: query_as(
                "SELECT user_id, friendship_token, friendship_token_id, key_package_public_key
                FROM qs_user_record ORDER BY user_id",
            )
            .fetch_all(pool)
            .await?,
            key_packages: query_as("SELECT id, key_package FROM key_package ORDER BY id")
                .fetch_all(pool)
                .await?,
            apq_key_packages: query_as("SELECT id, key_package FROM apq_key_package ORDER BY id")
                .fetch_all(pool)
                .await?,
            staged: query_as(
                "SELECT id, key_package, key_package_hash FROM qs_staged_key_package ORDER BY id",
            )
            .fetch_all(pool)
            .await?,
        })
    }

    async fn friendship_token(pool: &PgPool, user_id: Uuid) -> anyhow::Result<Option<Vec<u8>>> {
        Ok(
            sqlx::query_scalar("SELECT friendship_token FROM qs_user_record WHERE user_id = $1")
                .bind(user_id)
                .fetch_one(pool)
                .await?,
        )
    }

    fn assert_same_key_package(loaded: &queue_service::v1::KeyPackage, expected: &KeyPackage) {
        assert_eq!(loaded, &key_package_proto(expected));
    }

    fn assert_same_apq_key_package(
        loaded: &queue_service::v1::ApqKeyPackage,
        expected: &ApqKeyPackage,
    ) {
        assert_eq!(loaded, &apq_key_package_proto(expected));
    }

    #[sqlx::test]
    async fn converts_legacy_user(pool: PgPool) -> anyhow::Result<()> {
        let fixture = seed_legacy_user(&pool).await?;

        let summary = sweep(pool.clone()).await;
        assert_eq!(
            summary,
            BackfillSummary {
                users: 1,
                sealed_rows: 6,
                deleted_rows: 0,
            }
        );

        assert_converted(&pool, fixture.user_id, &fixture.token).await?;
        let converted = snapshot(&pool).await?;

        // Regular key packages go first and are deleted, last resort ones stay.
        let mut connection = pool.acquire().await?;
        let loaded =
            queue_service::v1::KeyPackage::load_user_key_package(&mut connection, &fixture.token)
                .await?;
        assert_same_key_package(&loaded, &fixture.key_package);
        let loaded =
            queue_service::v1::KeyPackage::load_user_key_package(&mut connection, &fixture.token)
                .await?;
        assert_same_key_package(&loaded, &fixture.last_resort_key_package);
        let loaded = queue_service::v1::ApqKeyPackage::load_user_key_package(
            &mut connection,
            &fixture.token,
        )
        .await?;
        assert_same_apq_key_package(&loaded, &fixture.apq_key_package);
        let loaded = queue_service::v1::ApqKeyPackage::load_user_key_package(
            &mut connection,
            &fixture.token,
        )
        .await?;
        assert_same_apq_key_package(&loaded, &fixture.last_resort_apq_key_package);

        // Restaging the same batch is accepted, so the backfilled plaintext
        // hashes match.
        let user = UserRecord::load(&pool, &QsUserId::from(fixture.user_id))
            .await?
            .unwrap();
        let owner = KeyPackageOwner::from(&user);
        let batch = StagedKeyPackages {
            user_id: user.user_id,
            batch_id: staged_batch_id(),
            key_packages: vec![StagedKeyPackage::new(
                &owner,
                &validated_key_package(&fixture.staged_key_package),
            )?],
            apq_key_packages: vec![StagedKeyPackage::new(
                &owner,
                &validated_apq_key_package(&fixture.staged_apq_key_package),
            )?],
        };
        let mut txn = pool.begin().await?;
        batch.stage(&mut txn).await?;
        txn.commit().await?;
        assert_eq!(snapshot(&pool).await?.staged, converted.staged);

        let mut txn = pool.begin().await?;
        StagedKeyPackages::promote(&mut txn, &batch.user_id, &batch.batch_id).await?;
        txn.commit().await?;

        let loaded =
            queue_service::v1::KeyPackage::load_user_key_package(&mut connection, &fixture.token)
                .await?;
        assert_same_key_package(&loaded, &fixture.staged_key_package);
        let loaded = queue_service::v1::ApqKeyPackage::load_user_key_package(
            &mut connection,
            &fixture.token,
        )
        .await?;
        assert_same_apq_key_package(&loaded, &fixture.staged_apq_key_package);

        Ok(())
    }

    #[sqlx::test]
    async fn qs_sweep_converts_legacy_user_after_startup(pool: PgPool) -> anyhow::Result<()> {
        let (user_id, _) = insert_legacy_user(&pool).await?;

        Qs::new_from_pool(
            pool.clone(),
            "example.com".parse()?,
            VersionPolicy::default(),
            0,
            CancellationToken::new(),
        )
        .await?;

        tokio::time::timeout(Duration::from_secs(10), async {
            while friendship_token(&pool, user_id).await?.is_some() {
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
            anyhow::Ok(())
        })
        .await??;
        Ok(())
    }

    #[sqlx::test]
    async fn second_run_changes_nothing(pool: PgPool) -> anyhow::Result<()> {
        seed_legacy_user(&pool).await?;
        sweep(pool.clone()).await;
        let converted = snapshot(&pool).await?;

        assert_eq!(sweep(pool.clone()).await, BackfillSummary::default());
        assert_eq!(snapshot(&pool).await?, converted);

        Ok(())
    }

    #[sqlx::test]
    async fn converted_users_are_left_alone(pool: PgPool) -> anyhow::Result<()> {
        let user = store_random_user_record(&pool).await?;
        let mut txn = pool.begin().await?;
        let owner = KeyPackageOwner::from(&user);
        queue_service::v1::KeyPackage::replace_multiple(
            &mut txn,
            &owner,
            &[key_package_proto(&build_key_package(false))],
        )
        .await?;
        queue_service::v1::ApqKeyPackage::replace_multiple(
            &mut txn,
            &owner,
            &[apq_key_package_proto(&build_apq_key_package(false))],
        )
        .await?;
        txn.commit().await?;
        let (other_user, _) = store_random_user_record_with_token(&pool).await?;
        UserRecord::soft_delete(&pool, other_user.user_id).await?;
        let before = snapshot(&pool).await?;

        assert_eq!(sweep(pool.clone()).await, BackfillSummary::default());
        assert_eq!(snapshot(&pool).await?, before);

        Ok(())
    }

    #[sqlx::test]
    async fn soft_deleted_legacy_user_is_converted(pool: PgPool) -> anyhow::Result<()> {
        let (user_id, token) = insert_legacy_user(&pool).await?;
        UserRecord::soft_delete(&pool, user_id.into()).await?;
        insert_live(
            &pool,
            "key_package",
            user_id,
            &legacy_mls(&build_key_package(true)),
            true,
        )
        .await?;

        let summary = sweep(pool.clone()).await;
        assert_eq!(
            summary,
            BackfillSummary {
                users: 1,
                sealed_rows: 1,
                deleted_rows: 0,
            }
        );

        assert_eq!(friendship_token(&pool, user_id).await?, None);
        let keys = FriendshipTokenKeys::derive(&token)?;
        let (id, encryption_key): (FriendshipTokenId, KeyPackageEncryptionKey) = query_as(
            "SELECT friendship_token_id, key_package_public_key
            FROM qs_user_record WHERE user_id = $1",
        )
        .bind(user_id)
        .fetch_one(&pool)
        .await?;
        assert_eq!(id, keys.id);
        assert_eq!(encryption_key, keys.encryption_key);
        let converted = snapshot(&pool).await?;
        assert!(legacy_plaintext(KeyPackageKind::Mls, &converted.key_packages[0].1).is_err());

        Ok(())
    }

    #[sqlx::test]
    async fn corrupt_legacy_rows_are_deleted(pool: PgPool) -> anyhow::Result<()> {
        let (user_id, token) = insert_legacy_user(&pool).await?;
        let key_package = build_key_package(false);
        let apq_key_package = build_apq_key_package(false);
        insert_live(
            &pool,
            "key_package",
            user_id,
            &legacy_mls(&key_package),
            false,
        )
        .await?;
        insert_live(&pool, "key_package", user_id, b"corrupt", false).await?;
        insert_live(
            &pool,
            "apq_key_package",
            user_id,
            &legacy_apq(&apq_key_package),
            false,
        )
        .await?;
        insert_live(&pool, "apq_key_package", user_id, b"corrupt", false).await?;
        insert_staged_batch(
            &pool,
            user_id,
            1,
            &[
                LegacyStagedRow {
                    key_package: legacy_mls(&build_key_package(false)),
                    is_apq: false,
                },
                LegacyStagedRow {
                    key_package: b"corrupt".to_vec(),
                    is_apq: true,
                },
            ],
        )
        .await?;
        let intact_batch = insert_staged_batch(
            &pool,
            user_id,
            2,
            &[LegacyStagedRow {
                key_package: legacy_mls(&build_key_package(false)),
                is_apq: false,
            }],
        )
        .await?;

        let summary = sweep(pool.clone()).await;
        assert_eq!(
            summary,
            BackfillSummary {
                users: 1,
                sealed_rows: 3,
                deleted_rows: 4,
            }
        );

        assert_eq!(friendship_token(&pool, user_id).await?, None);
        let converted = snapshot(&pool).await?;
        assert_eq!(converted.key_packages.len(), 1);
        assert_eq!(converted.apq_key_packages.len(), 1);
        assert_eq!(converted.staged.len(), 1);
        let batches: Vec<i32> =
            sqlx::query_scalar("SELECT id FROM qs_staged_key_package_batch ORDER BY id")
                .fetch_all(&pool)
                .await?;
        assert_eq!(batches, [intact_batch]);

        let mut connection = pool.acquire().await?;
        let loaded =
            queue_service::v1::KeyPackage::load_user_key_package(&mut connection, &token).await?;
        assert_same_key_package(&loaded, &key_package);
        let loaded =
            queue_service::v1::ApqKeyPackage::load_user_key_package(&mut connection, &token)
                .await?;
        assert_same_apq_key_package(&loaded, &apq_key_package);

        Ok(())
    }

    /// Checks that the user holds the keys derived from `token`.
    ///
    /// Also checks that the user no longer holds the token and that no stored
    /// key package is in the legacy format.
    async fn assert_converted(
        pool: &PgPool,
        user_id: Uuid,
        token: &FriendshipToken,
    ) -> anyhow::Result<()> {
        assert_eq!(friendship_token(pool, user_id).await?, None);
        let keys = FriendshipTokenKeys::derive(token)?;
        let (id, encryption_key): (FriendshipTokenId, KeyPackageEncryptionKey) = query_as(
            "SELECT friendship_token_id, key_package_public_key
            FROM qs_user_record WHERE user_id = $1",
        )
        .bind(user_id)
        .fetch_one(pool)
        .await?;
        assert_eq!(id, keys.id);
        assert_eq!(encryption_key, keys.encryption_key);

        let converted = snapshot(pool).await?;
        let stored = converted
            .key_packages
            .iter()
            .chain(&converted.apq_key_packages)
            .map(|(_, key_package)| key_package)
            .chain(
                converted
                    .staged
                    .iter()
                    .map(|(_, key_package, _)| key_package),
            );
        for key_package in stored {
            assert!(legacy_plaintext(KeyPackageKind::Mls, key_package).is_err());
            assert!(legacy_plaintext(KeyPackageKind::Apq, key_package).is_err());
        }
        assert!(converted.staged.iter().all(|(_, _, hash)| hash.is_some()));
        Ok(())
    }

    fn staged_batch_id() -> KeyPackageBatchId {
        KeyPackageBatchId {
            epoch_id: EpochId::new(EPOCH_ID.to_vec()),
            leaf_index: LeafNodeIndex::new(0),
            generation: 1,
        }
    }

    #[sqlx::test]
    async fn fetch_converts_legacy_user(pool: PgPool) -> anyhow::Result<()> {
        let fixture = seed_legacy_user(&pool).await?;
        let qs = qs(&pool).await?;

        let response = qs
            .qs_key_package(KeyPackageParams {
                sender: fixture.token.clone(),
            })
            .await?;
        assert_same_key_package(&response, &fixture.key_package);
        assert_converted(&pool, fixture.user_id, &fixture.token).await?;

        let response = qs
            .qs_key_package(KeyPackageParams {
                sender: fixture.token.clone(),
            })
            .await?;
        assert_same_key_package(&response, &fixture.last_resort_key_package);
        Ok(())
    }

    #[sqlx::test]
    async fn apq_fetch_converts_legacy_user(pool: PgPool) -> anyhow::Result<()> {
        let fixture = seed_legacy_user(&pool).await?;
        let qs = qs(&pool).await?;

        let loaded = qs.qs_apq_key_package(fixture.token.clone()).await?;
        assert_same_apq_key_package(&loaded, &fixture.apq_key_package);
        assert_converted(&pool, fixture.user_id, &fixture.token).await?;

        let loaded = qs.qs_apq_key_package(fixture.token.clone()).await?;
        assert_same_apq_key_package(&loaded, &fixture.last_resort_apq_key_package);
        Ok(())
    }

    #[sqlx::test]
    async fn fetch_with_unknown_token_fails(pool: PgPool) -> anyhow::Result<()> {
        seed_legacy_user(&pool).await?;
        let qs = qs(&pool).await?;
        let before = snapshot(&pool).await?;

        let token = FriendshipToken::random()?;
        assert!(
            qs.qs_key_package(KeyPackageParams {
                sender: token.clone(),
            })
            .await
            .is_err()
        );
        assert!(qs.qs_apq_key_package(token).await.is_err());
        assert_eq!(snapshot(&pool).await?, before);
        Ok(())
    }

    #[sqlx::test]
    async fn publish_converts_legacy_user(pool: PgPool) -> anyhow::Result<()> {
        let fixture = seed_legacy_user(&pool).await?;
        let client = store_random_client_record(&pool, fixture.user_id.into()).await?;
        let qs = qs(&pool).await?;

        let key_package = build_key_package(false);
        qs.qs_publish_key_packages(client.client_id, vec![key_package_proto(&key_package)])
            .await?;
        assert_converted(&pool, fixture.user_id, &fixture.token).await?;

        // The published key package replaces the regular one. The converted
        // last resort one stays.
        let mut connection = pool.acquire().await?;
        let loaded =
            queue_service::v1::KeyPackage::load_user_key_package(&mut connection, &fixture.token)
                .await?;
        assert_same_key_package(&loaded, &key_package);
        let loaded =
            queue_service::v1::KeyPackage::load_user_key_package(&mut connection, &fixture.token)
                .await?;
        assert_same_key_package(&loaded, &fixture.last_resort_key_package);
        Ok(())
    }

    #[sqlx::test]
    async fn apq_publish_converts_legacy_user(pool: PgPool) -> anyhow::Result<()> {
        let fixture = seed_legacy_user(&pool).await?;
        let client = store_random_client_record(&pool, fixture.user_id.into()).await?;
        let qs = qs(&pool).await?;

        let key_package = build_apq_key_package(false);
        qs.qs_publish_apq_key_packages(client.client_id, vec![apq_key_package_proto(&key_package)])
            .await?;
        assert_converted(&pool, fixture.user_id, &fixture.token).await?;

        let mut connection = pool.acquire().await?;
        let loaded = queue_service::v1::ApqKeyPackage::load_user_key_package(
            &mut connection,
            &fixture.token,
        )
        .await?;
        assert_same_apq_key_package(&loaded, &key_package);
        let loaded = queue_service::v1::ApqKeyPackage::load_user_key_package(
            &mut connection,
            &fixture.token,
        )
        .await?;
        assert_same_apq_key_package(&loaded, &fixture.last_resort_apq_key_package);
        Ok(())
    }

    #[sqlx::test]
    async fn stage_converts_legacy_user(pool: PgPool) -> anyhow::Result<()> {
        let fixture = seed_legacy_user(&pool).await?;
        let client = store_random_client_record(&pool, fixture.user_id.into()).await?;
        let qs = qs(&pool).await?;

        // Restaging the batch is accepted only if the conversion filled the
        // plaintext hashes.
        qs.qs_stage_key_packages(
            client.client_id,
            staged_batch_id(),
            vec![key_package_proto(&fixture.staged_key_package)],
            vec![apq_key_package_proto(&fixture.staged_apq_key_package)],
        )
        .await?;
        assert_converted(&pool, fixture.user_id, &fixture.token).await?;

        let mut txn = pool.begin().await?;
        StagedKeyPackages::promote(&mut txn, &fixture.user_id.into(), &staged_batch_id()).await?;
        txn.commit().await?;

        let mut connection = pool.acquire().await?;
        let loaded =
            queue_service::v1::KeyPackage::load_user_key_package(&mut connection, &fixture.token)
                .await?;
        assert_same_key_package(&loaded, &fixture.staged_key_package);
        let loaded = queue_service::v1::ApqKeyPackage::load_user_key_package(
            &mut connection,
            &fixture.token,
        )
        .await?;
        assert_same_apq_key_package(&loaded, &fixture.staged_apq_key_package);
        Ok(())
    }

    #[sqlx::test]
    async fn update_with_same_token_converts_legacy_user(pool: PgPool) -> anyhow::Result<()> {
        let fixture = seed_legacy_user(&pool).await?;
        let qs = qs(&pool).await?;

        qs.qs_update_user_record(UpdateUserRecordParams {
            sender: fixture.user_id.into(),
            user_record_auth_key: QsUserVerifyingKey::new_for_test(b"some_key".to_vec()),
            friendship_token: fixture.token.clone(),
        })
        .await?;
        assert_converted(&pool, fixture.user_id, &fixture.token).await?;

        let converted = snapshot(&pool).await?;
        assert_eq!(converted.key_packages.len(), 2);
        assert_eq!(converted.apq_key_packages.len(), 2);
        assert_eq!(converted.staged.len(), 2);
        let mut connection = pool.acquire().await?;
        let loaded =
            queue_service::v1::KeyPackage::load_user_key_package(&mut connection, &fixture.token)
                .await?;
        assert_same_key_package(&loaded, &fixture.key_package);
        Ok(())
    }

    #[sqlx::test]
    async fn update_with_new_token_replaces_legacy_token(pool: PgPool) -> anyhow::Result<()> {
        let fixture = seed_legacy_user(&pool).await?;
        let qs = qs(&pool).await?;

        let new_token = FriendshipToken::random()?;
        qs.qs_update_user_record(UpdateUserRecordParams {
            sender: fixture.user_id.into(),
            user_record_auth_key: QsUserVerifyingKey::new_for_test(b"some_key".to_vec()),
            friendship_token: new_token.clone(),
        })
        .await?;
        assert_converted(&pool, fixture.user_id, &new_token).await?;

        let converted = snapshot(&pool).await?;
        assert!(converted.key_packages.is_empty());
        assert!(converted.apq_key_packages.is_empty());
        assert!(converted.staged.is_empty());
        Ok(())
    }

    fn create_user_params(
        friendship_token: FriendshipToken,
    ) -> anyhow::Result<CreateUserRecordParams> {
        Ok(CreateUserRecordParams {
            user_record_auth_key: QsUserVerifyingKey::new_for_test(b"some_key".to_vec()),
            friendship_token,
            client_record_auth_key: QsClientVerifyingKey::new_for_test(b"key".to_vec()),
            queue_encryption_key: RatchetEncryptionKey::new_for_test(b"key".to_vec()),
            encrypted_push_token: None,
            initial_ratchet_secret: RatchetSecret::random()?,
        })
    }

    #[sqlx::test]
    async fn failed_fetch_rolls_back_conversion(pool: PgPool) -> anyhow::Result<()> {
        let fixture = seed_legacy_user(&pool).await?;
        query("DELETE FROM apq_key_package WHERE user_id = $1")
            .bind(fixture.user_id)
            .execute(&pool)
            .await?;
        let qs = qs(&pool).await?;
        let before = snapshot(&pool).await?;

        assert!(qs.qs_apq_key_package(fixture.token.clone()).await.is_err());
        assert_eq!(snapshot(&pool).await?, before);
        Ok(())
    }

    #[sqlx::test]
    async fn rejected_stage_rolls_back_conversion(pool: PgPool) -> anyhow::Result<()> {
        let fixture = seed_legacy_user(&pool).await?;
        let client = store_random_client_record(&pool, fixture.user_id.into()).await?;
        let qs = qs(&pool).await?;
        let before = snapshot(&pool).await?;

        // The staged batch holds different key packages.
        let staged = qs
            .qs_stage_key_packages(
                client.client_id,
                staged_batch_id(),
                vec![key_package_proto(&build_key_package(false))],
                vec![apq_key_package_proto(&build_apq_key_package(false))],
            )
            .await;
        assert!(matches!(
            staged,
            Err(QsStageKeyPackagesError::Stage(
                StageKeyPackageError::KeyPackageMismatch
            ))
        ));
        assert_eq!(snapshot(&pool).await?, before);
        Ok(())
    }

    #[sqlx::test]
    async fn create_with_legacy_users_token_fails(pool: PgPool) -> anyhow::Result<()> {
        let fixture = seed_legacy_user(&pool).await?;
        let qs = qs(&pool).await?;
        let before = snapshot(&pool).await?;

        let created = qs
            .qs_create_user_record(create_user_params(fixture.token.clone())?)
            .await;
        assert!(matches!(created, Err(QsCreateUserError::StorageError)));
        assert_eq!(snapshot(&pool).await?, before);

        assert_eq!(sweep(pool.clone()).await.users, 1);
        assert_converted(&pool, fixture.user_id, &fixture.token).await?;
        Ok(())
    }

    #[sqlx::test]
    async fn create_with_soft_deleted_legacy_users_token_fails(pool: PgPool) -> anyhow::Result<()> {
        let (user_id, token) = insert_legacy_user(&pool).await?;
        UserRecord::soft_delete(&pool, user_id.into()).await?;
        let qs = qs(&pool).await?;
        let before = snapshot(&pool).await?;

        let created = qs
            .qs_create_user_record(create_user_params(token.clone())?)
            .await;
        assert!(matches!(created, Err(QsCreateUserError::StorageError)));
        assert_eq!(snapshot(&pool).await?, before);

        assert_eq!(sweep(pool.clone()).await.users, 1);
        assert_converted(&pool, user_id, &token).await?;
        Ok(())
    }

    #[sqlx::test]
    async fn update_to_legacy_users_token_fails(pool: PgPool) -> anyhow::Result<()> {
        let fixture = seed_legacy_user(&pool).await?;
        let user = store_random_user_record(&pool).await?;
        let qs = qs(&pool).await?;
        let before = snapshot(&pool).await?;

        let updated = qs
            .qs_update_user_record(UpdateUserRecordParams {
                sender: user.user_id,
                user_record_auth_key: QsUserVerifyingKey::new_for_test(b"other_key".to_vec()),
                friendship_token: fixture.token.clone(),
            })
            .await;
        assert!(matches!(updated, Err(QsUpdateUserError::StorageError)));
        assert_eq!(snapshot(&pool).await?, before);

        assert_eq!(sweep(pool.clone()).await.users, 1);
        assert_converted(&pool, fixture.user_id, &fixture.token).await?;
        Ok(())
    }

    #[sqlx::test]
    async fn sweep_skips_user_a_request_is_converting(pool: PgPool) -> anyhow::Result<()> {
        let fixture = seed_legacy_user(&pool).await?;

        let mut request = pool.begin().await?;
        convert_if_legacy(request.as_mut(), fixture.user_id.into()).await?;

        let mut summary = BackfillSummary::default();
        assert!(matches!(
            sweep_step(&pool, &[], &mut summary).await,
            Ok(SweepStep::Waiting)
        ));
        request.commit().await?;
        assert!(matches!(
            sweep_step(&pool, &[], &mut summary).await,
            Ok(SweepStep::Done)
        ));
        assert_eq!(summary, BackfillSummary::default());

        assert_converted(&pool, fixture.user_id, &fixture.token).await?;
        let mut connection = pool.acquire().await?;
        let loaded =
            queue_service::v1::KeyPackage::load_user_key_package(&mut connection, &fixture.token)
                .await?;
        assert_same_key_package(&loaded, &fixture.key_package);
        Ok(())
    }

    #[sqlx::test]
    async fn sweep_converts_others_past_a_failing_user(pool: PgPool) -> anyhow::Result<()> {
        let (failing_user, failing_token) = insert_legacy_user(&pool).await?;
        let mut others = Vec::new();
        for _ in 0..3 {
            others.push(insert_legacy_user(&pool).await?);
        }
        // Another user already holds the identifier the failing user derives,
        // so its conversion violates the unique constraint.
        query(
            "INSERT INTO qs_user_record
            (user_id, verifying_key, friendship_token_id, key_package_public_key)
            VALUES ($1, 'verifying key', $2, 'public key')",
        )
        .bind(Uuid::new_v4())
        .bind(FriendshipTokenId::derive(&failing_token)?)
        .execute(&pool)
        .await?;
        // Records from before the QS checked the token length can hold
        // tokens the QS can't derive keys from.
        let short_token_user = Uuid::new_v4();
        query(
            "INSERT INTO qs_user_record (user_id, verifying_key, friendship_token)
            VALUES ($1, 'verifying key', $2)",
        )
        .bind(short_token_user)
        .bind(vec![0x01u8; 31])
        .execute(&pool)
        .await?;

        let sweep = tokio::spawn(sweep(pool.clone()));
        let converted = tokio::time::timeout(Duration::from_secs(10), async {
            loop {
                let remaining: i64 = query_scalar(
                    "SELECT count(*) FROM qs_user_record WHERE friendship_token IS NOT NULL",
                )
                .fetch_one(&pool)
                .await?;
                if remaining == 2 {
                    return anyhow::Ok(());
                }
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        })
        .await;
        let is_sweep_running = !sweep.is_finished();
        sweep.abort();
        converted??;

        assert!(is_sweep_running);
        assert!(friendship_token(&pool, failing_user).await?.is_some());
        assert!(friendship_token(&pool, short_token_user).await?.is_some());
        for (user_id, token) in &others {
            assert_converted(&pool, *user_id, token).await?;
        }
        Ok(())
    }

    #[sqlx::test]
    async fn owner_without_token_or_keys_is_reported(pool: PgPool) -> anyhow::Result<()> {
        let user_id = Uuid::new_v4();
        query("INSERT INTO qs_user_record (user_id, verifying_key) VALUES ($1, 'verifying key')")
            .bind(user_id)
            .execute(&pool)
            .await?;
        let client = store_random_client_record(&pool, user_id.into()).await?;

        let mut txn = pool.begin().await?;
        let result = UserRecord::lock_active_owner_for_write(txn.as_mut(), &client.client_id).await;
        assert!(matches!(
            result,
            Err(KeyPackageStorageError::MissingFriendshipTokenKeys { user_id: reported })
                if reported == user_id.into()
        ));
        Ok(())
    }

    #[sqlx::test]
    async fn fetch_waits_for_sweep_converting_the_user(pool: PgPool) -> anyhow::Result<()> {
        let fixture = seed_legacy_user(&pool).await?;
        let qs = qs(&pool).await?;

        let mut sweep_txn = pool.begin().await?;
        let user = lock_next_legacy_user(sweep_txn.as_mut(), &[])
            .await?
            .unwrap();
        convert_user(sweep_txn.as_mut(), user, &mut BackfillSummary::default()).await?;
        let sealed_apq_key_packages: Vec<(i32, Vec<u8>)> =
            query_as("SELECT id, key_package FROM apq_key_package ORDER BY id")
                .fetch_all(sweep_txn.as_mut())
                .await?;

        let fetch = tokio::spawn({
            let token = fixture.token.clone();
            async move { qs.qs_key_package(KeyPackageParams { sender: token }).await }
        });
        wait_for_lock_waiter(&pool).await?;
        sweep_txn.commit().await?;

        let response = fetch.await??;
        assert_same_key_package(&response, &fixture.key_package);
        assert_converted(&pool, fixture.user_id, &fixture.token).await?;
        // The fetch didn't convert the user again.
        assert_eq!(
            snapshot(&pool).await?.apq_key_packages,
            sealed_apq_key_packages
        );
        Ok(())
    }

    #[sqlx::test]
    async fn publish_waits_for_sweep_converting_the_user(pool: PgPool) -> anyhow::Result<()> {
        let fixture = seed_legacy_user(&pool).await?;
        let client = store_random_client_record(&pool, fixture.user_id.into()).await?;
        let qs = qs(&pool).await?;

        let mut sweep_txn = pool.begin().await?;
        let user = lock_next_legacy_user(sweep_txn.as_mut(), &[])
            .await?
            .unwrap();
        convert_user(sweep_txn.as_mut(), user, &mut BackfillSummary::default()).await?;
        let sealed_apq_key_packages: Vec<(i32, Vec<u8>)> =
            query_as("SELECT id, key_package FROM apq_key_package ORDER BY id")
                .fetch_all(sweep_txn.as_mut())
                .await?;

        let key_package = build_key_package(false);
        let publish = tokio::spawn({
            let key_package = key_package.clone();
            async move {
                qs.qs_publish_key_packages(client.client_id, vec![key_package_proto(&key_package)])
                    .await
            }
        });
        wait_for_lock_waiter(&pool).await?;
        sweep_txn.commit().await?;

        publish.await??;
        assert_converted(&pool, fixture.user_id, &fixture.token).await?;
        // The publish didn't convert the user again.
        assert_eq!(
            snapshot(&pool).await?.apq_key_packages,
            sealed_apq_key_packages
        );
        let mut connection = pool.acquire().await?;
        let loaded =
            queue_service::v1::KeyPackage::load_user_key_package(&mut connection, &fixture.token)
                .await?;
        assert_same_key_package(&loaded, &key_package);
        let loaded =
            queue_service::v1::KeyPackage::load_user_key_package(&mut connection, &fixture.token)
                .await?;
        assert_same_key_package(&loaded, &fixture.last_resort_key_package);
        Ok(())
    }
}
