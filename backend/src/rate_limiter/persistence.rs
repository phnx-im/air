// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Postgres storage of the rate limit buckets, one row per key.

use chrono::{DateTime, TimeDelta, Utc};
use sqlx::{PgExecutor, postgres::types::PgInterval, query, query_as};

use super::RlKey;

/// A leaky bucket of a key in the database.
///
/// - Empty bucket = full allowance.
/// - Full bucket = no allowance.
pub(super) struct RlBucket {
    /// Theoretical arrival time = the time when the bucket is drained empty.
    pub(super) tat: DateTime<Utc>,
}

impl RlBucket {
    /// Adds `drain_time` to the bucket of `key` at `now` if it drains empty by `deadline`, that is,
    /// `tat_new = max(tat, now) + drain_time iff tat_new <= deadline`.
    ///
    /// Returns whether it was added.
    pub(super) async fn try_add(
        connection: impl PgExecutor<'_>,
        key: &RlKey,
        now: DateTime<Utc>,
        drain_time: TimeDelta,
        deadline: DateTime<Utc>,
    ) -> sqlx::Result<bool> {
        let drain_time = PgInterval::try_from(drain_time).map_err(sqlx::Error::Encode)?;
        let added = query!(
            "INSERT INTO rate_limit_bucket (key_value, tat)
            VALUES ($1, $2::timestamptz + $3::interval)
            ON CONFLICT (key_value) DO UPDATE
                SET tat = GREATEST(rate_limit_bucket.tat, $2) + $3
                WHERE GREATEST(rate_limit_bucket.tat, $2) + $3 <= $4
            RETURNING tat",
            key.serialize(),
            now,
            drain_time,
            deadline
        )
        .fetch_optional(connection)
        .await?;
        Ok(added.is_some())
    }

    pub(super) async fn load(
        connection: impl PgExecutor<'_>,
        key: &RlKey,
    ) -> sqlx::Result<Option<Self>> {
        query_as!(
            RlBucket,
            "SELECT tat FROM rate_limit_bucket WHERE key_value = $1",
            key.serialize()
        )
        .fetch_optional(connection)
        .await
    }

    /// Deletes the buckets that are empty at `now`.
    ///
    /// Skips buckets locked by a charge in an open transaction, so the sweep
    /// neither waits for it nor holds up charges of the buckets it already
    /// deleted. The next sweep gets them.
    pub(super) async fn delete_empty(
        connection: impl PgExecutor<'_>,
        now: DateTime<Utc>,
    ) -> sqlx::Result<()> {
        query!(
            "DELETE FROM rate_limit_bucket WHERE key_value IN (
                SELECT key_value FROM rate_limit_bucket
                WHERE tat <= $1
                FOR UPDATE SKIP LOCKED
            )",
            now
        )
        .execute(connection)
        .await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use chrono::SubsecRound;
    use sqlx::{Connection, PgPool, query, query_scalar};

    use crate::{
        rate_limiter::{RlDecision, RlOperation, charge, sweep_empty_buckets},
        settings::WindowLimit,
    };

    use super::*;

    /// One unit of `LIMIT` drains in a day.
    const LIMIT: WindowLimit = WindowLimit {
        limit: 10,
        window: TimeDelta::days(10),
    };

    fn test_key(custom: &[u8]) -> RlKey {
        RlKey::new(RlOperation::ReserveGroupId, &[custom])
    }

    /// The current time as Postgres stores it, in microseconds.
    fn now() -> DateTime<Utc> {
        Utc::now().round_subsecs(6)
    }

    async fn bucket_count(pool: &PgPool) -> i64 {
        query_scalar!(r#"SELECT COUNT(*) AS "count!" FROM rate_limit_bucket"#)
            .fetch_one(pool)
            .await
            .unwrap()
    }

    #[sqlx::test]
    async fn charges_over_the_limit_are_denied(pool: PgPool) {
        let mut connection = pool.acquire().await.unwrap();
        let key = test_key(b"test");
        let now = now();

        assert!(
            charge(&mut connection, LIMIT, &key, 6, now)
                .await
                .unwrap()
                .is_allowed()
        );
        assert!(
            charge(&mut connection, LIMIT, &key, 4, now)
                .await
                .unwrap()
                .is_allowed()
        );
        assert!(
            !charge(&mut connection, LIMIT, &key, 1, now)
                .await
                .unwrap()
                .is_allowed()
        );
        assert_eq!(bucket_count(&pool).await, 1);
    }

    #[sqlx::test]
    async fn the_bucket_drains_over_the_window(pool: PgPool) {
        let mut connection = pool.acquire().await.unwrap();
        let key = test_key(b"test");
        let start = now();
        assert!(
            charge(&mut connection, LIMIT, &key, 10, start)
                .await
                .unwrap()
                .is_allowed()
        );

        let later = start + TimeDelta::days(3);
        assert!(
            !charge(&mut connection, LIMIT, &key, 4, later)
                .await
                .unwrap()
                .is_allowed()
        );
        assert!(
            charge(&mut connection, LIMIT, &key, 3, later)
                .await
                .unwrap()
                .is_allowed()
        );

        let drained = later + LIMIT.window;
        assert!(
            charge(&mut connection, LIMIT, &key, 10, drained)
                .await
                .unwrap()
                .is_allowed()
        );
    }

    #[sqlx::test]
    async fn an_idle_bucket_holds_no_more_than_the_limit(pool: PgPool) {
        let mut connection = pool.acquire().await.unwrap();
        let key = test_key(b"test");
        let start = now();
        assert!(
            charge(&mut connection, LIMIT, &key, 10, start)
                .await
                .unwrap()
                .is_allowed()
        );

        let idle = start + LIMIT.window * 3;
        assert!(
            charge(&mut connection, LIMIT, &key, 10, idle)
                .await
                .unwrap()
                .is_allowed()
        );
        assert!(
            !charge(&mut connection, LIMIT, &key, 1, idle)
                .await
                .unwrap()
                .is_allowed()
        );
    }

    #[sqlx::test]
    async fn a_denial_retries_once_the_charge_fits(pool: PgPool) {
        let mut connection = pool.acquire().await.unwrap();
        let key = test_key(b"test");
        let start = now();
        assert!(
            charge(&mut connection, LIMIT, &key, 9, start)
                .await
                .unwrap()
                .is_allowed()
        );

        // 4 of the 5 units have to drain first.
        let retry_at = start + TimeDelta::days(4);
        assert_eq!(
            charge(&mut connection, LIMIT, &key, 5, start)
                .await
                .unwrap(),
            RlDecision::Denied {
                retry_at: Some(retry_at)
            }
        );
        assert!(
            charge(&mut connection, LIMIT, &key, 5, retry_at)
                .await
                .unwrap()
                .is_allowed()
        );
    }

    #[sqlx::test]
    async fn a_charge_over_the_limit_never_fits(pool: PgPool) {
        let mut connection = pool.acquire().await.unwrap();
        assert_eq!(
            charge(&mut connection, LIMIT, &test_key(b"test"), 11, now())
                .await
                .unwrap(),
            RlDecision::Denied { retry_at: None }
        );
        assert_eq!(bucket_count(&pool).await, 0);
    }

    #[sqlx::test]
    async fn keys_have_separate_buckets(pool: PgPool) {
        let mut connection = pool.acquire().await.unwrap();
        let now = now();

        assert!(
            charge(&mut connection, LIMIT, &test_key(b"a"), 10, now)
                .await
                .unwrap()
                .is_allowed()
        );
        assert!(
            charge(&mut connection, LIMIT, &test_key(b"b"), 10, now)
                .await
                .unwrap()
                .is_allowed()
        );
        assert!(
            !charge(&mut connection, LIMIT, &test_key(b"a"), 1, now)
                .await
                .unwrap()
                .is_allowed()
        );
    }

    #[sqlx::test]
    async fn concurrent_charges_fill_the_bucket_once_each(pool: PgPool) {
        const CHARGES: usize = 20;
        const LIMIT: WindowLimit = WindowLimit {
            limit: 5,
            window: TimeDelta::days(5),
        };
        let key = test_key(b"test");
        let now = now();

        let mut charges = Vec::with_capacity(CHARGES);
        for _ in 0..CHARGES {
            let pool = pool.clone();
            let key = key.clone();
            charges.push(tokio::spawn(async move {
                let mut connection = pool.acquire().await.unwrap();
                charge(&mut connection, LIMIT, &key, 1, now)
                    .await
                    .unwrap()
                    .is_allowed()
            }));
        }

        let mut allowed: u64 = 0;
        for task in charges {
            if task.await.expect("charge task panicked") {
                allowed += 1;
            }
        }
        assert_eq!(allowed, LIMIT.limit);
    }

    #[sqlx::test]
    async fn delete_empty_keeps_filled_buckets(pool: PgPool) {
        let mut connection = pool.acquire().await.unwrap();
        let start = now();
        assert!(
            charge(&mut connection, LIMIT, &test_key(b"old"), 1, start)
                .await
                .unwrap()
                .is_allowed()
        );
        let later = start + TimeDelta::days(1);
        assert!(
            charge(&mut connection, LIMIT, &test_key(b"new"), 1, later)
                .await
                .unwrap()
                .is_allowed()
        );

        RlBucket::delete_empty(&pool, later).await.unwrap();

        assert_eq!(bucket_count(&pool).await, 1);
        assert!(
            RlBucket::load(&pool, &test_key(b"new"))
                .await
                .unwrap()
                .is_some()
        );
    }

    #[sqlx::test]
    async fn a_charge_of_zero_fits_without_touching_the_bucket(pool: PgPool) {
        let mut connection = pool.acquire().await.unwrap();
        let key = test_key(b"test");
        let now = now();

        assert!(
            charge(&mut connection, LIMIT, &key, LIMIT.limit, now)
                .await
                .unwrap()
                .is_allowed()
        );
        assert!(
            charge(&mut connection, LIMIT, &key, 0, now)
                .await
                .unwrap()
                .is_allowed()
        );
        assert_eq!(
            RlBucket::load(&pool, &key).await.unwrap().unwrap().tat,
            now + LIMIT.window
        );
    }

    #[sqlx::test]
    async fn a_database_error_fails_the_charge(pool: PgPool) {
        let mut connection = pool.acquire().await.unwrap();
        let mut txn = connection.begin().await.unwrap();
        query("SELECT 1 / 0").execute(&mut *txn).await.unwrap_err();

        charge(&mut txn, LIMIT, &test_key(b"test"), 1, now())
            .await
            .unwrap_err();
    }

    #[sqlx::test]
    async fn the_sweep_deletes_empty_buckets(pool: PgPool) {
        let mut connection = pool.acquire().await.unwrap();
        let drained = now() - TimeDelta::days(2);
        assert!(
            charge(&mut connection, LIMIT, &test_key(b"test"), 1, drained)
                .await
                .unwrap()
                .is_allowed()
        );

        let sweep = tokio::spawn(sweep_empty_buckets(pool.clone(), Duration::from_millis(10)));
        tokio::time::timeout(Duration::from_secs(5), async {
            while bucket_count(&pool).await > 0 {
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        })
        .await
        .expect("the sweep did not delete the empty bucket");
        sweep.abort();
    }
}
