// SPDX-FileCopyrightText: 2025 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Rate Limiter

use std::time::Duration;

use chrono::{DateTime, Utc};
use sha2::{Digest, Sha256};
use sqlx::PgPool;
use tracing::error;

use crate::settings::WindowLimit;

mod persistence;

pub(crate) const ALLOWANCE_SWEEP_INTERVAL: Duration = Duration::from_hours(1);

/// Deletes expired charges every `period`, so keys that stop sending requests do
/// not keep their rows forever.
pub(crate) async fn sweep_expired_allowances(pool: PgPool, period: Duration) {
    let mut interval = tokio::time::interval(period);
    loop {
        interval.tick().await;
        if let Err(error) = persistence::delete_expired(&pool, Utc::now()).await {
            error!(%error, "Failed to delete expired allowances");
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
}

impl RlOperation {
    fn service_name(self) -> &'static [u8] {
        match self {
            RlOperation::ReserveGroupId
            | RlOperation::ProvisionUpload
            | RlOperation::ProvisionDebugLogs => b"ds",
            RlOperation::RelayProvision | RlOperation::RelayLink => b"rs",
        }
    }

    fn rpc_name(self) -> &'static [u8] {
        match self {
            RlOperation::ReserveGroupId => b"reserve_group_id",
            RlOperation::RelayProvision => b"multi_device_provision_client",
            RlOperation::RelayLink => b"multi_device_link_client",
            RlOperation::ProvisionUpload => b"provision_upload",
            RlOperation::ProvisionDebugLogs => b"provision_debug_logs",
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

/// Charges `cost` against the allowance of `key` at `now` if it fits in
/// `limit`. A charge counts against its key for `limit.window` after it was
/// accepted. A cost above `limit.limit` never fits, and a cost of 0 always fits.
/// Allows the charge when the database fails, so an unreachable database does
/// not lock users out.
pub(crate) async fn charge(
    pool: &PgPool,
    limit: WindowLimit,
    key: &RlKey,
    cost: u64,
    now: DateTime<Utc>,
) -> RlDecision {
    persistence::try_consume(pool, limit, key, cost, now)
        .await
        .unwrap_or_else(|error| {
            error!(%error, "Failed to charge allowance in Postgres");
            RlDecision::Allowed
        })
}
