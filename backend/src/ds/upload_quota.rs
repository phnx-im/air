// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Per-user quotas on the bytes provisioned for uploads.

use aircommon::identifiers::UserId;
use airprotos::delivery_service::v1::StorageObjectType;
use chrono::{DateTime, Utc};

use crate::{
    rate_limiter::{RlDecision, RlKey, RlOperation, charge},
    settings::StorageSettings,
};

use super::{Ds, attachments::ProvisionObjectError};

/// Uploads are charged in whole multiples of this many bytes, so a quota of
/// `limit` bytes keeps at most `limit / CHARGE_GRANULE` charges per user.
const CHARGE_GRANULE: u64 = 64 * 1024;

impl Ds {
    /// Charges `content_length` bytes, rounded up to [`CHARGE_GRANULE`], to the
    /// quota of `payer` for objects of `object_type`. Everything fits when no
    /// quota is configured. Fails with
    /// [`ProvisionObjectError::QuotaExceeded`] when the quota has no room for
    /// the upload.
    pub(super) async fn charge_upload(
        &self,
        settings: &StorageSettings,
        payer: &UserId,
        object_type: StorageObjectType,
        content_length: u64,
    ) -> Result<(), ProvisionObjectError> {
        let (operation, quota) = match object_type {
            StorageObjectType::DebugLogs => (
                RlOperation::ProvisionDebugLogs,
                settings.debug_logs_upload_quota,
            ),
            StorageObjectType::Unspecified
            | StorageObjectType::Attachment
            | StorageObjectType::GroupProfile
            | StorageObjectType::UserProfile => {
                (RlOperation::ProvisionUpload, settings.upload_quota)
            }
        };
        let Some(quota) = quota else {
            return Ok(());
        };

        let key = RlKey::new(operation, &[b"user_uuid", payer.uuid().as_bytes()]);
        let now = Utc::now();
        let cost = charged_bytes(content_length, quota.limit);
        match charge(&self.db_pool, quota, &key, cost, now).await {
            RlDecision::Allowed => Ok(()),
            RlDecision::Denied { retry_at } => Err(ProvisionObjectError::QuotaExceeded {
                limit_bytes: quota.limit,
                retry_after_secs: retry_at.map_or(0, |retry_at| seconds_until(now, retry_at)),
            }),
        }
    }
}

/// The bytes charged for an upload of `content_length` bytes against a quota
/// of `limit` bytes: `content_length` rounded up to a multiple of
/// [`CHARGE_GRANULE`], but at most `limit` when the upload itself fits.
fn charged_bytes(content_length: u64, limit: u64) -> u64 {
    let rounded = content_length
        .div_ceil(CHARGE_GRANULE)
        .saturating_mul(CHARGE_GRANULE);
    if content_length <= limit {
        rounded.min(limit)
    } else {
        content_length
    }
}

/// Whole seconds from `now` until `at`, rounded up and at least 1.
fn seconds_until(now: DateTime<Utc>, at: DateTime<Utc>) -> u64 {
    let millis = u64::try_from((at - now).num_milliseconds()).unwrap_or(0);
    millis.div_ceil(1000).max(1)
}

#[cfg(test)]
mod test {
    use chrono::TimeDelta;

    use super::*;

    #[test]
    fn charges_round_up_to_the_granule() {
        const LIMIT: u64 = 10 * CHARGE_GRANULE;
        assert_eq!(charged_bytes(1, LIMIT), CHARGE_GRANULE);
        assert_eq!(charged_bytes(CHARGE_GRANULE, LIMIT), CHARGE_GRANULE);
        assert_eq!(charged_bytes(CHARGE_GRANULE + 1, LIMIT), 2 * CHARGE_GRANULE);
    }

    #[test]
    fn rounding_never_pushes_a_fitting_upload_over_the_limit() {
        assert_eq!(charged_bytes(60, 100), 100);
        assert_eq!(charged_bytes(100, 100), 100);
        assert_eq!(charged_bytes(101, 100), 101);
    }

    #[test]
    fn retry_seconds_round_up() {
        let now = Utc::now();
        assert_eq!(seconds_until(now, now + TimeDelta::milliseconds(1)), 1);
        assert_eq!(seconds_until(now, now + TimeDelta::milliseconds(1001)), 2);
        assert_eq!(seconds_until(now, now + TimeDelta::seconds(60)), 60);
        assert_eq!(seconds_until(now, now - TimeDelta::seconds(5)), 1);
    }
}
