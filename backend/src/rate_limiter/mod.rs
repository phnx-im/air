// SPDX-FileCopyrightText: 2025 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Rate Limiter

use std::time::Duration;

use chrono::{DateTime, TimeDelta, Utc};
use metrics::{counter, describe_counter};
use sha2::{Digest, Sha256};
use sqlx::{Acquire, PgConnection, PgPool, Postgres};
use tracing::error;

use crate::settings::WindowLimit;

mod identity;
mod persistence;

pub(crate) use identity::{Identity, RpcMethod, charge_identity, recharge_identity};

use persistence::RlBucket;

pub(crate) const BUCKET_SWEEP_INTERVAL: Duration = Duration::from_hours(1);

const METRIC_STORAGE_ERRORS: &str = "air_rate_limit_storage_errors_total";

pub(crate) fn describe_metrics() {
    describe_counter!(
        METRIC_STORAGE_ERRORS,
        "Rate limit charges allowed because the database failed, by operation"
    );
    describe_counter!(
        identity::METRIC_REJECTED,
        "Requests rejected by the rate limit of their authenticated identity, by gRPC method"
    );
}

/// Deletes empty buckets every `period`, so keys that stop sending requests do
/// not keep their rows forever.
pub(crate) async fn sweep_empty_buckets(pool: PgPool, period: Duration) {
    let mut interval = tokio::time::interval(period);
    loop {
        interval.tick().await;
        if let Err(error) = RlBucket::delete_empty(&pool, Utc::now()).await {
            error!(%error, "Failed to delete empty rate limit buckets");
        }
    }
}

/// Whether a charge against an allowance was accepted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RlDecision {
    Allowed,
    /// The charge was denied. `retry_at` is the earliest time it would fit
    /// again, or `None` if its cost exceeds the limit, so it never fits.
    Denied {
        retry_at: Option<DateTime<Utc>>,
    },
}

impl RlDecision {
    pub(crate) fn is_allowed(self) -> bool {
        matches!(self, RlDecision::Allowed)
    }
}

/// A rate-limited operation. Operations sharing a variant share an allowance.
#[derive(Debug, Clone, Copy)]
pub(crate) enum RlOperation {
    /// Creating a group, which claims a reserved group id.
    ReserveGroupId,
    /// Opening a linking session on the relay.
    RelayProvision,
    /// Attaching to a linking session on the relay.
    RelayLink,
    /// Provisioning an upload of an attachment or a profile, charged by size.
    ProvisionUpload,
    /// Provisioning an upload of debug logs, charged by size.
    ProvisionDebugLogs,
    /// Any authenticated request of a gRPC method.
    Rpc {
        service: &'static str,
        method: RpcMethod,
    },
}

impl RlOperation {
    fn service_name(self) -> &'static [u8] {
        match self {
            RlOperation::ReserveGroupId
            | RlOperation::ProvisionUpload
            | RlOperation::ProvisionDebugLogs => b"ds",
            RlOperation::RelayProvision | RlOperation::RelayLink => b"rs",
            RlOperation::Rpc { service, .. } => service.as_bytes(),
        }
    }

    fn rpc_name(self) -> &'static str {
        match self {
            RlOperation::ReserveGroupId => "reserve_group_id",
            RlOperation::RelayProvision => "multi_device_provision_client",
            RlOperation::RelayLink => "multi_device_link_client",
            RlOperation::ProvisionUpload => "provision_upload",
            RlOperation::ProvisionDebugLogs => "provision_debug_logs",
            RlOperation::Rpc { method, .. } => method.as_str(),
        }
    }
}

#[derive(Debug, Clone)]
pub(crate) struct RlKey {
    operation: RlOperation,
    key: [u8; 32],
}

impl RlKey {
    pub(crate) fn new(operation: RlOperation, custom: &[&[u8]]) -> Self {
        let key = {
            let mut hasher = Sha256::new();

            for part in [operation.service_name(), operation.rpc_name().as_bytes()]
                .into_iter()
                .chain(custom.iter().copied())
            {
                hasher.update((part.len() as u32).to_be_bytes());
                hasher.update(part);
            }

            hasher.finalize().into()
        };

        RlKey { operation, key }
    }

    pub(crate) fn serialize(&self) -> &[u8] {
        &self.key
    }
}

/// Charges `cost` against the bucket of `key` at `now` if it fits in `limit`.
///
/// The bucket holds max `limit.limit` and drains it over `limit.window`. When
/// the bucket is full, nothing can be charged anymore.
///
/// `db` is a pool or a connection, which may be in a transaction. The charge
/// runs in its own transaction, a savepoint in the latter case, so a failure
/// leaves the caller's transaction usable. A failure in the database allows the
/// charge, not to lock out users in case of an outage.
pub(crate) async fn charge(
    db: impl Acquire<'_, Database = Postgres>,
    limit: WindowLimit,
    key: &RlKey,
    cost: u64,
    now: DateTime<Utc>,
) -> RlDecision {
    if cost == 0 {
        return RlDecision::Allowed;
    }
    let Some(drain_time) = drain_time(limit, cost) else {
        return RlDecision::Denied { retry_at: None };
    };
    let result = async {
        let mut txn = db.begin().await?;
        let decision = try_charge(&mut txn, limit.window, key, drain_time, now).await?;
        txn.commit().await?;
        Ok(decision)
    }
    .await;
    allow_on_error(result, key)
}

/// Allows the charge if the database failed, so an outage does not lock out
/// users.
fn allow_on_error(result: sqlx::Result<RlDecision>, key: &RlKey) -> RlDecision {
    result.unwrap_or_else(|error| {
        error!(%error, "Failed to charge rate limit bucket");
        counter!(METRIC_STORAGE_ERRORS, "operation" => key.operation.rpc_name()).increment(1);
        RlDecision::Allowed
    })
}

async fn try_charge(
    connection: &mut PgConnection,
    window: TimeDelta,
    key: &RlKey,
    drain_time: TimeDelta,
    now: DateTime<Utc>,
) -> sqlx::Result<RlDecision> {
    if RlBucket::try_add(&mut *connection, key, now, drain_time, now + window).await? {
        return Ok(RlDecision::Allowed);
    }
    let retry_at = match RlBucket::load(&mut *connection, key).await? {
        Some(bucket) => bucket.tat.max(now) + drain_time - window,
        None => now,
    };
    Ok(RlDecision::Denied {
        retry_at: Some(retry_at),
    })
}

/// The time `cost` adds to a bucket of `limit`, rounded to whole microseconds.
///
/// None if `cost` exceeds the limit and so never fits.
fn drain_time(limit: WindowLimit, cost: u64) -> Option<TimeDelta> {
    if cost == 0 {
        return Some(TimeDelta::zero());
    }
    if limit.limit < cost {
        return None;
    }
    let window = limit.window.num_microseconds()?;
    // u128 arithmetic to avoid overflows
    let window = u128::try_from(window).ok()?;
    // window [µs] × cost [some unit] / limit [some unit] = drain_time [µs]
    let micros = (window * u128::from(cost)).div_ceil(u128::from(limit.limit));
    Some(TimeDelta::microseconds(i64::try_from(micros).ok()?))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn window_limit(limit: u64, window: TimeDelta) -> WindowLimit {
        WindowLimit { limit, window }
    }

    #[test]
    fn drain_time_is_the_share_of_the_window() {
        let limit = window_limit(10, TimeDelta::days(10));
        assert_eq!(drain_time(limit, 0), Some(TimeDelta::zero()));
        assert_eq!(drain_time(limit, 3), Some(TimeDelta::days(3)));
        assert_eq!(drain_time(limit, 10), Some(TimeDelta::days(10)));
        assert_eq!(drain_time(limit, 11), None);
    }

    #[test]
    fn drain_time_rounds_up_to_a_microsecond() {
        let limit = window_limit(3, TimeDelta::seconds(1));
        assert_eq!(drain_time(limit, 1), Some(TimeDelta::microseconds(333_334)));

        let bytes = window_limit(u64::MAX, TimeDelta::days(7));
        assert_eq!(drain_time(bytes, 1), Some(TimeDelta::microseconds(1)));
    }

    #[test]
    fn drain_time_does_not_overflow() {
        let limit = window_limit(u64::MAX, TimeDelta::microseconds(i64::MAX));
        assert_eq!(drain_time(limit, u64::MAX), Some(limit.window));
    }
}
