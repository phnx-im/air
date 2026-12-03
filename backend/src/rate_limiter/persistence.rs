// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Postgres storage of the allowances. Each accepted charge is a row that counts
//! against its key until it ages out of the window.

use chrono::{DateTime, Utc};
use sqlx::{PgExecutor, PgPool, query, query_scalar};

use crate::{
    errors::StorageError,
    rate_limiter::{RlDecision, RlKey},
    settings::WindowLimit,
    window_counter::bucket_lock_key,
};

/// The class of the advisory locks that serialize charges per key. The
/// two-int form of `pg_advisory_xact_lock` shares one namespace across the
/// database.
const CHARGE_LOCK_CLASS: i32 = 0x524c_4556;

/// Charges `cost` against the allowance of `key` at `now` if it fits in
/// `limit`. A cost above `limit.limit` never fits, and a cost of 0 always fits
/// without being recorded.
pub(super) async fn try_consume(
    pool: &PgPool,
    limit: WindowLimit,
    key: &RlKey,
    cost: u64,
    now: DateTime<Utc>,
) -> Result<RlDecision, StorageError> {
    if cost > limit.limit {
        return Ok(RlDecision::Denied { retry_at: None });
    }
    if cost == 0 {
        return Ok(RlDecision::Allowed);
    }
    let expires_at = now + limit.window;
    let limit = saturating_i64(limit.limit);
    let cost = saturating_i64(cost);

    let mut transaction = pool.begin().await?;
    query!(
        "SELECT pg_advisory_xact_lock($1, $2)",
        CHARGE_LOCK_CLASS,
        bucket_lock_key(&key.key),
    )
    .execute(&mut *transaction)
    .await?;

    let used = query_scalar!(
        r#"SELECT COALESCE(SUM(cost), 0)::bigint AS "used!"
        FROM allowance_event
        WHERE key_value = $1 AND expires_at > $2"#,
        key.serialize(),
        now,
    )
    .fetch_one(&mut *transaction)
    .await?;

    let excess = used.saturating_add(cost).saturating_sub(limit);
    if excess <= 0 {
        query!(
            "INSERT INTO allowance_event (key_value, cost, expires_at)
            VALUES ($1, $2, $3)",
            key.serialize(),
            cost,
            expires_at,
        )
        .execute(&mut *transaction)
        .await?;
        transaction.commit().await?;
        return Ok(RlDecision::Allowed);
    }

    // The charge fits once the oldest charges worth `excess` have expired.
    // Since `cost` is at most the limit, `excess` is at most `used`, so such
    // charges exist. The sweep doesn't take the key's lock, so it may have
    // deleted some of them since the sum; the charge then fits by now.
    let retry_at = query_scalar!(
        r#"SELECT expires_at AS "expires_at!"
        FROM (
            SELECT
                expires_at,
                (SUM(cost) OVER (ORDER BY expires_at))::bigint AS freed
            FROM allowance_event
            WHERE key_value = $1 AND expires_at > $2
        ) AS charges
        WHERE freed >= $3
        ORDER BY expires_at
        LIMIT 1"#,
        key.serialize(),
        now,
        excess,
    )
    .fetch_optional(&mut *transaction)
    .await?;
    transaction.commit().await?;
    Ok(RlDecision::Denied {
        retry_at: Some(retry_at.unwrap_or(now)),
    })
}

fn saturating_i64(value: u64) -> i64 {
    value.try_into().unwrap_or(i64::MAX)
}

/// Deletes all charges expired at `now`.
pub(super) async fn delete_expired(
    connection: impl PgExecutor<'_>,
    now: DateTime<Utc>,
) -> Result<(), sqlx::Error> {
    query!("DELETE FROM allowance_event WHERE expires_at <= $1", now)
        .execute(connection)
        .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use chrono::{SubsecRound, TimeDelta};

    use crate::rate_limiter::{RlOperation, charge, sweep_expired_allowances};

    use super::*;

    const TIME_WINDOW: TimeDelta = TimeDelta::days(7);
    const LIMIT: WindowLimit = WindowLimit {
        limit: 10,
        window: TIME_WINDOW,
    };

    fn test_key(custom: &[u8]) -> RlKey {
        RlKey::new(RlOperation::ReserveGroupId, &[custom])
    }

    /// The current time as Postgres stores it, in microseconds.
    fn now() -> DateTime<Utc> {
        Utc::now().round_subsecs(6)
    }

    async fn event_count(pool: &PgPool) -> i64 {
        query_scalar!(r#"SELECT COUNT(*) AS "count!" FROM allowance_event"#)
            .fetch_one(pool)
            .await
            .unwrap()
    }

    #[sqlx::test]
    async fn charges_over_the_limit_are_denied(pool: PgPool) {
        let key = test_key(b"test");
        let now = now();

        assert!(charge(&pool, LIMIT, &key, 6, now).await.is_allowed());
        assert!(charge(&pool, LIMIT, &key, 4, now).await.is_allowed());
        assert!(!charge(&pool, LIMIT, &key, 1, now).await.is_allowed());
        assert_eq!(event_count(&pool).await, 2);
    }

    #[sqlx::test]
    async fn charges_age_out_one_by_one(pool: PgPool) {
        let key = test_key(b"test");
        let start = now();
        let later = start + TimeDelta::days(1);

        assert!(charge(&pool, LIMIT, &key, 6, start).await.is_allowed());
        assert!(charge(&pool, LIMIT, &key, 4, later).await.is_allowed());
        assert!(!charge(&pool, LIMIT, &key, 6, later).await.is_allowed());

        // Only the first charge has expired here, which frees 6.
        let after_first = start + TIME_WINDOW;
        assert!(
            !charge(&pool, LIMIT, &key, 7, after_first)
                .await
                .is_allowed()
        );
        assert!(
            charge(&pool, LIMIT, &key, 6, after_first)
                .await
                .is_allowed()
        );
    }

    #[sqlx::test]
    async fn a_denial_retries_once_enough_charges_expire(pool: PgPool) {
        let key = test_key(b"test");
        let start = now();

        for day in 0..3 {
            let at = start + TimeDelta::days(day);
            assert!(charge(&pool, LIMIT, &key, 3, at).await.is_allowed());
        }

        // 9 of 10 are used. A charge of 5 needs the two oldest charges to
        // expire.
        let at = start + TimeDelta::days(3);
        assert_eq!(
            charge(&pool, LIMIT, &key, 5, at).await,
            RlDecision::Denied {
                retry_at: Some(start + TimeDelta::days(1) + TIME_WINDOW)
            }
        );
    }

    #[sqlx::test]
    async fn a_charge_over_the_limit_never_fits(pool: PgPool) {
        assert_eq!(
            charge(&pool, LIMIT, &test_key(b"test"), 11, now()).await,
            RlDecision::Denied { retry_at: None }
        );
        assert_eq!(event_count(&pool).await, 0);
    }

    #[sqlx::test]
    async fn keys_have_separate_allowances(pool: PgPool) {
        let now = now();

        assert!(
            charge(&pool, LIMIT, &test_key(b"a"), 10, now)
                .await
                .is_allowed()
        );
        assert!(
            charge(&pool, LIMIT, &test_key(b"b"), 10, now)
                .await
                .is_allowed()
        );
        assert!(
            !charge(&pool, LIMIT, &test_key(b"a"), 1, now)
                .await
                .is_allowed()
        );
    }

    #[sqlx::test]
    async fn concurrent_charges_spend_the_allowance_once_each(pool: PgPool) {
        const CHARGES: usize = 20;
        const LIMIT: WindowLimit = WindowLimit {
            limit: 5,
            window: TIME_WINDOW,
        };
        let key = test_key(b"test");
        let now = now();

        let mut charges = Vec::with_capacity(CHARGES);
        for _ in 0..CHARGES {
            let pool = pool.clone();
            let key = key.clone();
            charges.push(tokio::spawn(async move {
                charge(&pool, LIMIT, &key, 1, now).await.is_allowed()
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
    async fn delete_expired_keeps_live_charges(pool: PgPool) {
        let start = now();
        assert!(
            charge(&pool, LIMIT, &test_key(b"old"), 1, start)
                .await
                .is_allowed()
        );
        let later = start + TimeDelta::days(1);
        assert!(
            charge(&pool, LIMIT, &test_key(b"new"), 1, later)
                .await
                .is_allowed()
        );

        delete_expired(&pool, start + TIME_WINDOW).await.unwrap();

        assert_eq!(event_count(&pool).await, 1);
    }

    #[sqlx::test]
    async fn a_charge_of_zero_fits_without_a_record(pool: PgPool) {
        let key = test_key(b"test");
        let now = now();

        assert!(
            charge(&pool, LIMIT, &key, LIMIT.limit, now)
                .await
                .is_allowed()
        );
        assert!(charge(&pool, LIMIT, &key, 0, now).await.is_allowed());
        assert_eq!(event_count(&pool).await, 1);
    }

    #[sqlx::test]
    async fn an_unreachable_database_allows_the_charge(pool: PgPool) {
        pool.close().await;

        assert!(
            charge(&pool, LIMIT, &test_key(b"test"), 1, now())
                .await
                .is_allowed()
        );
    }

    #[sqlx::test]
    async fn the_sweep_deletes_expired_charges(pool: PgPool) {
        let expired = now() - TIME_WINDOW - TimeDelta::minutes(1);
        assert!(
            charge(&pool, LIMIT, &test_key(b"test"), 1, expired)
                .await
                .is_allowed()
        );

        let sweep = tokio::spawn(sweep_expired_allowances(
            pool.clone(),
            Duration::from_millis(10),
        ));
        tokio::time::timeout(Duration::from_secs(5), async {
            while event_count(&pool).await > 0 {
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        })
        .await
        .expect("the sweep did not delete the expired charge");
        sweep.abort();
    }
}
