// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Seals the key packages of all users with a plaintext friendship token while
//! no server uses the database.

use std::{collections::HashMap, sync::Arc, time::Instant};

use aircommon::{codec::PersistenceCodec, messages::FriendshipToken};
use apqmls::messages::{ApqKeyPackage, ApqKeyPackageIn};
use mls_assist::openmls::{key_packages::KeyPackageIn, prelude::KeyPackage};
use rayon::prelude::*;
use sha2::{Digest, Sha256};
use sqlx::{AssertSqlSafe, PgPool, PgTransaction, query, query_as};
use tls_codec::{DeserializeBytes, Serialize as _};
use tracing::{info, warn};
use uuid::Uuid;

use crate::{
    qs::{
        friendship_token_keys::FriendshipTokenKeys,
        key_package::{
            ApqKeyPackageParts, KeyPackageKind, KeyPackagePlaintext, SealedKeyPackage,
            StorableKeyPackage, open_key_package,
        },
    },
    settings::DatabaseSettings,
};

type Error = Box<dyn std::error::Error + Send + Sync>;
type Keys = Arc<HashMap<Uuid, FriendshipTokenKeys>>;

const CHUNK_SIZE: i64 = 10_000;

#[derive(Debug, Clone, Copy)]
pub struct SealKeyPackagesOptions {
    pub threads: usize,
    /// Seal and verify everything, but write nothing and take no lock
    pub dry_run: bool,
    /// Delete rows that don't parse instead of aborting
    pub delete_corrupt: bool,
}

/// What [`seal_key_packages`] changed.
#[derive(Debug, Default)]
pub struct SealKeyPackagesSummary {
    pub users: usize,
    /// Includes rows deleted later with their staged batch
    pub sealed_rows: usize,
    /// Rows that don't parse
    pub corrupt_rows: usize,
}

/// A table holding key packages and how to rewrite it.
struct Table {
    name: &'static str,
    /// Selects `(id, user_id, is_apq, key_package)` of legacy users after `$1`
    select: &'static str,
    /// Sets the sealed key package `u.key_package` and its hash `u.hash`
    update: &'static str,
    /// Deletes rows `$1` that don't parse
    delete: &'static str,
}

const TABLES: [Table; 3] = [
    Table {
        name: "key_package",
        select: "SELECT t.id, t.user_id, false, t.key_package FROM key_package t
            JOIN qs_user_record u USING (user_id)
            WHERE u.friendship_token IS NOT NULL AND t.id > $1 ORDER BY t.id LIMIT $2",
        update: "UPDATE key_package t SET key_package = u.key_package
            FROM UNNEST($1::int4[], $2::bytea[], $3::bytea[]) AS u(id, key_package, hash)
            WHERE t.id = u.id",
        delete: "DELETE FROM key_package WHERE id = ANY($1)",
    },
    Table {
        name: "apq_key_package",
        select: "SELECT t.id, t.user_id, true, t.key_package FROM apq_key_package t
            JOIN qs_user_record u USING (user_id)
            WHERE u.friendship_token IS NOT NULL AND t.id > $1 ORDER BY t.id LIMIT $2",
        update: "UPDATE apq_key_package t SET key_package = u.key_package
            FROM UNNEST($1::int4[], $2::bytea[], $3::bytea[]) AS u(id, key_package, hash)
            WHERE t.id = u.id",
        delete: "DELETE FROM apq_key_package WHERE id = ANY($1)",
    },
    Table {
        name: "qs_staged_key_package",
        select: "SELECT s.id, b.user_id, s.is_apq, s.key_package FROM qs_staged_key_package s
            JOIN qs_staged_key_package_batch b ON b.id = s.batch_id
            JOIN qs_user_record u ON u.user_id = b.user_id
            WHERE u.friendship_token IS NOT NULL AND s.id > $1 ORDER BY s.id LIMIT $2",
        update: "UPDATE qs_staged_key_package t
            SET key_package = u.key_package, key_package_hash = u.hash
            FROM UNNEST($1::int4[], $2::bytea[], $3::bytea[]) AS u(id, key_package, hash)
            WHERE t.id = u.id",
        // A batch is only usable as a whole.
        delete: "DELETE FROM qs_staged_key_package_batch WHERE id IN
            (SELECT batch_id FROM qs_staged_key_package WHERE id = ANY($1))",
    },
];

/// Seals the key packages of all users with a plaintext friendship token.
///
/// Runs the migrations on `database` first, then converts everything in one
/// transaction that locks the affected tables, so a running server blocks
/// instead of racing. Every sealed row must open to the bytes the legacy row
/// was served as, or nothing is committed. A dry run skips the migrations,
/// the lock and all writes.
pub async fn seal_key_packages(
    database: &DatabaseSettings,
    options: SealKeyPackagesOptions,
) -> Result<SealKeyPackagesSummary, Error> {
    let pool = PgPool::connect(&database.connection_string()).await?;
    if !options.dry_run {
        sqlx::migrate!("./migrations").run(&pool).await?;
    }
    seal_all(&pool, options).await
}

async fn seal_all(
    pool: &PgPool,
    options: SealKeyPackagesOptions,
) -> Result<SealKeyPackagesSummary, Error> {
    let workers = Arc::new(
        rayon::ThreadPoolBuilder::new()
            .num_threads(options.threads)
            .build()?,
    );

    let mut txn = pool.begin().await?;
    if options.dry_run {
        query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ, READ ONLY")
            .execute(txn.as_mut())
            .await?;
    } else {
        query(
            "LOCK TABLE qs_user_record, key_package, apq_key_package,
            qs_staged_key_package_batch, qs_staged_key_package IN EXCLUSIVE MODE",
        )
        .execute(txn.as_mut())
        .await?;
    }

    let started = Instant::now();
    let users: Vec<(Uuid, FriendshipToken)> = query_as(
        "SELECT user_id, friendship_token FROM qs_user_record
        WHERE friendship_token IS NOT NULL",
    )
    .fetch_all(txn.as_mut())
    .await?;
    let keys: Keys = Arc::new(
        on_rayon(&workers, move || {
            users
                .into_par_iter()
                .map(|(user_id, token)| Ok((user_id, FriendshipTokenKeys::derive(&token)?)))
                .collect::<Result<_, Error>>()
        })
        .await??,
    );
    info!(users = keys.len(), elapsed = ?started.elapsed(), "Derived keys");

    let mut summary = SealKeyPackagesSummary {
        users: keys.len(),
        ..Default::default()
    };
    for table in &TABLES {
        seal_table(&mut txn, &workers, &keys, table, options, &mut summary).await?;
    }
    if summary.corrupt_rows > 0 && !options.delete_corrupt {
        return Err(format!(
            "{} rows don't parse, rerun with --delete-corrupt to delete them",
            summary.corrupt_rows
        )
        .into());
    }

    if options.dry_run {
        info!(?summary, "Dry run, rolling back");
        txn.rollback().await?;
        return Ok(summary);
    }

    let user_ids: Vec<Uuid> = keys.keys().copied().collect();
    let ids: Vec<Vec<u8>> = keys.values().map(|k| k.id.as_bytes().to_vec()).collect();
    let public_keys: Vec<Vec<u8>> = keys
        .values()
        .map(|k| k.encryption_key.clone().into_bytes())
        .collect();
    query(
        "UPDATE qs_user_record r
        SET friendship_token_id = u.id, key_package_public_key = u.public_key,
            friendship_token = NULL
        FROM UNNEST($1::uuid[], $2::bytea[], $3::bytea[]) AS u(user_id, id, public_key)
        WHERE r.user_id = u.user_id",
    )
    .bind(&user_ids)
    .bind(&ids)
    .bind(&public_keys)
    .execute(txn.as_mut())
    .await?;

    txn.commit().await?;
    Ok(summary)
}

async fn seal_table(
    txn: &mut PgTransaction<'_>,
    workers: &Arc<rayon::ThreadPool>,
    keys: &Keys,
    table: &Table,
    options: SealKeyPackagesOptions,
    summary: &mut SealKeyPackagesSummary,
) -> Result<(), Error> {
    let started = Instant::now();
    let mut last_id = i32::MIN;
    loop {
        let rows: Vec<(i32, Uuid, bool, Vec<u8>)> = query_as(AssertSqlSafe(table.select))
            .bind(last_id)
            .bind(CHUNK_SIZE)
            .fetch_all(txn.as_mut())
            .await?;
        let Some((id, ..)) = rows.last() else {
            break;
        };
        last_id = *id;

        let keys = keys.clone();
        let name = table.name;
        let sealed: Vec<(i32, Option<SealedKeyPackage>)> = on_rayon(workers, move || {
            rows.into_par_iter()
                .map(|(id, user_id, is_apq, stored)| {
                    seal_row(is_apq, &stored, &keys[&user_id])
                        .map(|sealed| {
                            if sealed.is_none() {
                                warn!(table = name, id, %user_id, "Key package doesn't parse");
                            }
                            (id, sealed)
                        })
                        .map_err(|error| format!("{name} row {id}: {error}").into())
                })
                .collect::<Result<_, Error>>()
        })
        .await??;

        let mut ids = Vec::new();
        let mut key_packages = Vec::new();
        let mut hashes = Vec::new();
        let mut corrupt = Vec::new();
        for (id, sealed) in sealed {
            match sealed {
                Some(sealed) => {
                    ids.push(id);
                    key_packages.push(sealed.stored);
                    hashes.push(sealed.plaintext_hash.to_vec());
                }
                None => corrupt.push(id),
            }
        }
        summary.sealed_rows += ids.len();
        summary.corrupt_rows += corrupt.len();
        if options.dry_run {
            continue;
        }
        query(AssertSqlSafe(table.update))
            .bind(&ids)
            .bind(&key_packages)
            .bind(&hashes)
            .execute(txn.as_mut())
            .await?;
        if options.delete_corrupt {
            query(AssertSqlSafe(table.delete))
                .bind(&corrupt)
                .execute(txn.as_mut())
                .await?;
        }
    }
    info!(table = table.name, elapsed = ?started.elapsed(), "Sealed table");
    Ok(())
}

/// Seals a legacy row and checks that it opens to what the row was served as.
///
/// Returns `None` if the row doesn't parse.
fn seal_row(
    is_apq: bool,
    stored: &[u8],
    keys: &FriendshipTokenKeys,
) -> Result<Option<SealedKeyPackage>, Error> {
    let (served, plaintext) = match (served_legacy(is_apq, stored), decode_legacy(is_apq, stored)) {
        (None, None) => return Ok(None),
        (Some(served), Some(plaintext)) => (served, plaintext),
        _ => return Err("legacy decoders disagree".into()),
    };
    let sealed = SealedKeyPackage::seal(&plaintext, &keys.id, &keys.encryption_key)?;

    let kind = if is_apq {
        KeyPackageKind::Apq
    } else {
        KeyPackageKind::Mls
    };
    let opened = open_key_package(&sealed.stored, kind, keys)?;
    let hash: [u8; 32] = Sha256::digest(PersistenceCodec::to_vec(&opened)?).into();
    if hash != sealed.plaintext_hash {
        return Err("plaintext hash mismatch".into());
    }
    let reopened = if is_apq {
        let key_package = ApqKeyPackage::from_plaintext(opened)?;
        vec![
            key_package.t_key_package().tls_serialize_detached()?,
            key_package.pq_key_package().tls_serialize_detached()?,
        ]
    } else {
        vec![KeyPackage::from_plaintext(opened)?.tls_serialize_detached()?]
    };
    if reopened != served {
        return Err("sealed key package doesn't open to the served bytes".into());
    }
    Ok(Some(sealed))
}

/// The TLS encoding the legacy server sent for a row, decoded like it did.
fn served_legacy(is_apq: bool, stored: &[u8]) -> Option<Vec<Vec<u8>>> {
    if is_apq {
        let (t, rest) = KeyPackageIn::tls_deserialize_bytes(stored).ok()?;
        let pq = KeyPackageIn::tls_deserialize_exact_bytes(rest).ok()?;
        let key_package = ApqKeyPackageIn::new(t, pq).unwrap_verified();
        Some(vec![
            key_package.t_key_package().tls_serialize_detached().ok()?,
            key_package.pq_key_package().tls_serialize_detached().ok()?,
        ])
    } else {
        let key_package: KeyPackage = PersistenceCodec::from_slice(stored).ok()?;
        Some(vec![key_package.tls_serialize_detached().ok()?])
    }
}

/// Decodes a key package stored in the legacy, unsealed format.
fn decode_legacy(is_apq: bool, stored: &[u8]) -> Option<KeyPackagePlaintext> {
    if is_apq {
        // Two TLS-encoded key packages back to back
        let (_, pq) = KeyPackageIn::tls_deserialize_bytes(stored).ok()?;
        KeyPackageIn::tls_deserialize_exact_bytes(pq).ok()?;
        let t = &stored[..stored.len() - pq.len()];
        Some(KeyPackagePlaintext::Apq(ApqKeyPackageParts {
            t_key_package: t.to_vec(),
            pq_key_package: pq.to_vec(),
        }))
    } else {
        let key_package: KeyPackage = PersistenceCodec::from_slice(stored).ok()?;
        Some(KeyPackagePlaintext::Mls(
            key_package.tls_serialize_detached().ok()?,
        ))
    }
}

/// Runs `f` on `workers` without blocking the async runtime.
async fn on_rayon<T: Send + 'static>(
    workers: &Arc<rayon::ThreadPool>,
    f: impl FnOnce() -> T + Send + 'static,
) -> Result<T, Error> {
    let workers = workers.clone();
    Ok(tokio::task::spawn_blocking(move || workers.install(f)).await?)
}

#[cfg(test)]
mod tests {
    use sqlx::query_scalar;

    use super::*;
    use crate::qs::staged_key_package::tests::{build_apq_key_package, build_key_package};

    fn options(dry_run: bool, delete_corrupt: bool) -> SealKeyPackagesOptions {
        SealKeyPackagesOptions {
            threads: 2,
            dry_run,
            delete_corrupt,
        }
    }

    async fn run(
        pool: &PgPool,
        options: SealKeyPackagesOptions,
    ) -> anyhow::Result<SealKeyPackagesSummary> {
        seal_all(pool, options)
            .await
            .map_err(anyhow::Error::from_boxed)
    }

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
    ) -> anyhow::Result<()> {
        query(AssertSqlSafe(format!(
            "INSERT INTO {table} (user_id, key_package, is_last_resort) VALUES ($1, $2, FALSE)"
        )))
        .bind(user_id)
        .bind(key_package)
        .execute(pool)
        .await?;
        Ok(())
    }

    /// Inserts a staged batch with `(key_package, is_apq)` rows.
    async fn insert_staged_batch(
        pool: &PgPool,
        user_id: Uuid,
        rows: &[(Vec<u8>, bool)],
    ) -> anyhow::Result<()> {
        let batch_id: i32 = query_scalar(
            "INSERT INTO qs_staged_key_package_batch (user_id, epoch_id, leaf_index, generation)
            VALUES ($1, 'epoch', 0, 1) RETURNING id",
        )
        .bind(user_id)
        .fetch_one(pool)
        .await?;
        for (key_package, is_apq) in rows {
            query(
                "INSERT INTO qs_staged_key_package (batch_id, key_package, is_last_resort, is_apq)
                VALUES ($1, $2, FALSE, $3)",
            )
            .bind(batch_id)
            .bind(key_package)
            .bind(is_apq)
            .execute(pool)
            .await?;
        }
        Ok(())
    }

    async fn count(pool: &PgPool, table: &str) -> anyhow::Result<i64> {
        Ok(
            query_scalar(AssertSqlSafe(format!("SELECT count(*) FROM {table}")))
                .fetch_one(pool)
                .await?,
        )
    }

    #[sqlx::test]
    async fn converts_legacy_user(pool: PgPool) -> anyhow::Result<()> {
        let (user_id, token) = insert_legacy_user(&pool).await?;
        let mls = build_key_package(false);
        let apq = build_apq_key_package(false);
        let staged_mls = build_key_package(false);
        let staged_apq = build_apq_key_package(false);
        insert_live(&pool, "key_package", user_id, &legacy_mls(&mls)).await?;
        insert_live(&pool, "apq_key_package", user_id, &legacy_apq(&apq)).await?;
        insert_staged_batch(
            &pool,
            user_id,
            &[
                (legacy_mls(&staged_mls), false),
                (legacy_apq(&staged_apq), true),
            ],
        )
        .await?;

        let summary = run(&pool, options(false, false)).await?;

        assert_eq!(
            (summary.users, summary.sealed_rows, summary.corrupt_rows),
            (1, 4, 0)
        );
        let remaining: Option<Vec<u8>> =
            query_scalar("SELECT friendship_token FROM qs_user_record WHERE user_id = $1")
                .bind(user_id)
                .fetch_one(&pool)
                .await?;
        assert!(remaining.is_none());

        let mut connection = pool.acquire().await?;
        let loaded = KeyPackage::load_user_key_package(&mut connection, &token).await?;
        assert_eq!(loaded.to_plaintext()?, mls.to_plaintext()?);
        let loaded = ApqKeyPackage::load_user_key_package(&mut connection, &token).await?;
        assert_eq!(loaded.to_plaintext()?, apq.to_plaintext()?);

        let keys = FriendshipTokenKeys::derive(&token)?;
        let staged: Vec<(Vec<u8>, Vec<u8>, bool)> = query_as(
            "SELECT key_package, key_package_hash, is_apq FROM qs_staged_key_package
            ORDER BY is_apq",
        )
        .fetch_all(&pool)
        .await?;
        let expected = [staged_mls.to_plaintext()?, staged_apq.to_plaintext()?];
        assert_eq!(staged.len(), expected.len());
        for ((stored, hash, is_apq), expected) in staged.iter().zip(expected) {
            let kind = if *is_apq {
                KeyPackageKind::Apq
            } else {
                KeyPackageKind::Mls
            };
            let plaintext = open_key_package(stored, kind, &keys)?;
            assert_eq!(plaintext, expected);
            let digest: [u8; 32] = Sha256::digest(PersistenceCodec::to_vec(&plaintext)?).into();
            assert_eq!(hash.as_slice(), digest);
        }
        Ok(())
    }

    async fn insert_user_with_corrupt_rows(pool: &PgPool) -> anyhow::Result<()> {
        let (user_id, _) = insert_legacy_user(pool).await?;
        insert_live(
            pool,
            "key_package",
            user_id,
            &legacy_mls(&build_key_package(false)),
        )
        .await?;
        insert_live(pool, "key_package", user_id, b"garbage").await?;
        insert_live(pool, "apq_key_package", user_id, b"garbage").await?;
        insert_staged_batch(
            pool,
            user_id,
            &[
                (legacy_mls(&build_key_package(false)), false),
                (b"garbage".to_vec(), true),
            ],
        )
        .await?;
        Ok(())
    }

    async fn snapshot(pool: &PgPool) -> anyhow::Result<Vec<Vec<u8>>> {
        Ok(query_scalar(
            "SELECT key_package FROM key_package
            UNION ALL SELECT key_package FROM apq_key_package
            UNION ALL SELECT key_package FROM qs_staged_key_package
            UNION ALL SELECT friendship_token FROM qs_user_record
            ORDER BY 1",
        )
        .fetch_all(pool)
        .await?)
    }

    #[sqlx::test]
    async fn deletes_unparsable_rows_on_request(pool: PgPool) -> anyhow::Result<()> {
        insert_user_with_corrupt_rows(&pool).await?;

        let summary = run(&pool, options(false, true)).await?;

        assert_eq!(summary.corrupt_rows, 3);
        assert_eq!(count(&pool, "key_package").await?, 1);
        assert_eq!(count(&pool, "apq_key_package").await?, 0);
        assert_eq!(count(&pool, "qs_staged_key_package_batch").await?, 0);
        assert_eq!(count(&pool, "qs_staged_key_package").await?, 0);
        Ok(())
    }

    #[sqlx::test]
    async fn unparsable_rows_abort(pool: PgPool) -> anyhow::Result<()> {
        insert_user_with_corrupt_rows(&pool).await?;
        let before = snapshot(&pool).await?;

        assert!(run(&pool, options(false, false)).await.is_err());

        assert_eq!(snapshot(&pool).await?, before);
        Ok(())
    }

    #[sqlx::test]
    async fn dry_run_changes_nothing(pool: PgPool) -> anyhow::Result<()> {
        let (user_id, _) = insert_legacy_user(&pool).await?;
        insert_live(
            &pool,
            "key_package",
            user_id,
            &legacy_mls(&build_key_package(false)),
        )
        .await?;
        let before = snapshot(&pool).await?;

        let summary = run(&pool, options(true, false)).await?;

        assert_eq!((summary.users, summary.sealed_rows), (1, 1));
        assert_eq!(snapshot(&pool).await?, before);
        Ok(())
    }
}
