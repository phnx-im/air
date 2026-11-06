// SPDX-FileCopyrightText: 2025 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Rate Limiter

use std::time::Duration;

use chrono::{DateTime, TimeDelta, Utc};
use sha2::{Digest, Sha256};
use sqlx::PgPool;
use tracing::error;

pub(crate) mod provider;
pub(crate) mod rolling;

pub(crate) const ALLOWANCE_SWEEP_INTERVAL: Duration = Duration::from_hours(1);

/// Deletes expired allowances and rolling-window charges every `period`, so
/// keys that stop sending requests do not keep their rows forever.
pub(crate) async fn sweep_expired_allowances(pool: PgPool, period: Duration) {
    let mut interval = tokio::time::interval(period);
    loop {
        interval.tick().await;
        let now = Utc::now();
        if let Err(error) = provider::persistence::delete_expired(&pool, now).await {
            error!(%error, "Failed to delete expired allowances");
        }
        if let Err(error) = rolling::persistence::delete_expired(&pool, now).await {
            error!(%error, "Failed to delete expired rolling-window charges");
        }
    }
}

#[derive(Debug, Clone)]
pub(crate) struct RlConfig {
    /// The allowance per window, in units of cost.
    pub(crate) limit: u64,
    pub(crate) time_window: TimeDelta,
}

/// Whether a charge against an allowance was accepted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RlDecision {
    Allowed,
    /// The charge was denied. `retry_at` is the earliest time it would fit
    /// again, or `None` if that is unknown or it never fits.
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
}

impl RlOperation {
    fn service_name(self) -> &'static [u8] {
        match self {
            RlOperation::ReserveGroupId => b"ds",
            RlOperation::RelayProvision | RlOperation::RelayLink => b"rs",
        }
    }

    fn rpc_name(self) -> &'static [u8] {
        match self {
            RlOperation::ReserveGroupId => b"reserve_group_id",
            RlOperation::RelayProvision => b"multi_device_provision_client",
            RlOperation::RelayLink => b"multi_device_link_client",
        }
    }
}

#[derive(Debug, Clone)]
pub(crate) struct RlKey {
    key: [u8; 32],
}

impl RlKey {
    pub(crate) fn new(operation: RlOperation, custom: &[&[u8]]) -> Self {
        let key = {
            let mut hasher = Sha256::new();

            for part in [operation.service_name(), operation.rpc_name()]
                .into_iter()
                .chain(custom.iter().copied())
            {
                hasher.update((part.len() as u32).to_be_bytes());
                hasher.update(part);
            }

            hasher.finalize().into()
        };

        RlKey { key }
    }

    pub(crate) fn serialize(&self) -> &[u8] {
        &self.key
    }
}

pub(crate) trait StorageProvider {
    /// Atomically charges `cost` against the allowance of `key` at `now` if it
    /// fits, and reports the decision.
    async fn try_consume(
        &self,
        config: &RlConfig,
        key: &RlKey,
        cost: u64,
        now: DateTime<Utc>,
    ) -> RlDecision;
}

pub(crate) struct RateLimiter<S: StorageProvider> {
    config: RlConfig,
    storage: S,
}

impl<S: StorageProvider> RateLimiter<S> {
    pub(crate) fn new(config: RlConfig, storage: S) -> Self {
        RateLimiter { config, storage }
    }

    /// Charges `cost` against the allowance of `key` at `now` if it fits. A cost above the limit
    /// never fits.
    pub(crate) async fn allowed(&self, key: RlKey, cost: u64, now: DateTime<Utc>) -> RlDecision {
        if cost > self.config.limit {
            return RlDecision::Denied { retry_at: None };
        }
        self.storage
            .try_consume(&self.config, &key, cost, now)
            .await
    }
}

fn saturating_i64(value: u64) -> i64 {
    value.try_into().unwrap_or(i64::MAX)
}
