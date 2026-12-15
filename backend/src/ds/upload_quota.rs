// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Per-user quotas on the bytes provisioned for uploads.

use aircommon::identifiers::UserId;
use airprotos::delivery_service::v1::StorageObjectType;
use chrono::{DateTime, Utc};

use crate::{
    rate_limiter::{RlDecision, RlKey, RlOperation, allow_on_error, charge},
    settings::StorageSettings,
};

use super::{Ds, attachments::ProvisionObjectError};

impl Ds {
    /// Charges `content_length` bytes to the quota of `payer` for objects of
    /// `object_type`.
    ///
    /// Everything fits when no quota is configured. Fails with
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
        let result = match self.db_pool.acquire().await {
            Ok(mut connection) => charge(&mut connection, quota, &key, content_length, now).await,
            Err(error) => Err(error),
        };
        match allow_on_error(result, &key) {
            RlDecision::Allowed => Ok(()),
            RlDecision::Denied { retry_at } => Err(ProvisionObjectError::QuotaExceeded {
                limit_bytes: quota.limit,
                retry_after_secs: retry_at.map(|retry_at| seconds_until(now, retry_at)),
            }),
        }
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
    fn retry_seconds_round_up() {
        let now = Utc::now();
        assert_eq!(seconds_until(now, now + TimeDelta::milliseconds(1)), 1);
        assert_eq!(seconds_until(now, now + TimeDelta::milliseconds(1001)), 2);
        assert_eq!(seconds_until(now, now + TimeDelta::seconds(60)), 60);
        assert_eq!(seconds_until(now, now - TimeDelta::seconds(5)), 1);
    }
}
