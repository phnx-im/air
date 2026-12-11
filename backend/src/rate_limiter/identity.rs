// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Rate limits per gRPC method and authenticated identity.

use aircommon::identifiers::{QsClientId, QsUserId, QualifiedGroupId, UserId, UsernameHash};
use chrono::{DateTime, Utc};
use metrics::counter;
use mls_assist::openmls::prelude::LeafNodeIndex;
use sqlx::{Acquire, Postgres};
use tonic::{Status, metadata::MetadataValue};

use crate::settings::IdentityRateLimitsSettings;

use super::{RlDecision, RlKey, RlOperation, charge};

pub(super) const METRIC_REJECTED: &str = "air_identity_rate_limited_total";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RpcMethod {
    // AS
    StageUserProfile,
    MergeUserProfile,
    IssueTokens,
    IssueTokenBatch,
    ReportSpam,
    PublishConnectionPackages,
    DeleteUsername,
    RefreshUsername,
    ListenUsername,
    // AS and QS
    DeleteUser,
    // QS
    UpdateUser,
    CreateClient,
    UpdateClient,
    DeleteClient,
    PublishKeyPackages,
    StageKeyPackages,
    PublishApqKeyPackages,
    Listen,
    // DS
    Resync,
    ApqResync,
    SelfRemove,
    ApqSelfRemove,
    SendMessage,
    DeleteGroup,
    ApqDeleteGroup,
    GroupOperation,
    ApqGroupOperation,
    UpdateProfileKey,
    ProvisionAttachment,
    GetAttachmentUrl,
    TargetedMessage,
}

impl RpcMethod {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            RpcMethod::StageUserProfile => "StageUserProfile",
            RpcMethod::MergeUserProfile => "MergeUserProfile",
            RpcMethod::IssueTokens => "IssueTokens",
            RpcMethod::IssueTokenBatch => "IssueTokenBatch",
            RpcMethod::ReportSpam => "ReportSpam",
            RpcMethod::PublishConnectionPackages => "PublishConnectionPackages",
            RpcMethod::DeleteUsername => "DeleteUsername",
            RpcMethod::RefreshUsername => "RefreshUsername",
            RpcMethod::ListenUsername => "ListenUsername",
            RpcMethod::DeleteUser => "DeleteUser",
            RpcMethod::UpdateUser => "UpdateUser",
            RpcMethod::CreateClient => "CreateClient",
            RpcMethod::UpdateClient => "UpdateClient",
            RpcMethod::DeleteClient => "DeleteClient",
            RpcMethod::PublishKeyPackages => "PublishKeyPackages",
            RpcMethod::StageKeyPackages => "StageKeyPackages",
            RpcMethod::PublishApqKeyPackages => "PublishApqKeyPackages",
            RpcMethod::Listen => "Listen",
            RpcMethod::Resync => "Resync",
            RpcMethod::ApqResync => "ApqResync",
            RpcMethod::SelfRemove => "SelfRemove",
            RpcMethod::ApqSelfRemove => "ApqSelfRemove",
            RpcMethod::SendMessage => "SendMessage",
            RpcMethod::DeleteGroup => "DeleteGroup",
            RpcMethod::ApqDeleteGroup => "ApqDeleteGroup",
            RpcMethod::GroupOperation => "GroupOperation",
            RpcMethod::ApqGroupOperation => "ApqGroupOperation",
            RpcMethod::UpdateProfileKey => "UpdateProfileKey",
            RpcMethod::ProvisionAttachment => "ProvisionAttachment",
            RpcMethod::GetAttachmentUrl => "GetAttachmentUrl",
            RpcMethod::TargetedMessage => "TargetedMessage",
        }
    }
}

/// Who a request is authenticated as.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Identity<'a> {
    AsUser(&'a UserId),
    AsUsername(&'a UsernameHash),
    QsUser(&'a QsUserId),
    QsClient(&'a QsClientId),
    /// Leaf indices are reused, so resyncing into another leaf starts with a
    /// fresh allowance.
    DsMember(&'a QualifiedGroupId, LeafNodeIndex),
    DsUser(&'a UserId),
}

impl Identity<'_> {
    fn service(self) -> &'static str {
        match self {
            Identity::AsUser(_) | Identity::AsUsername(_) => "as",
            Identity::QsUser(_) | Identity::QsClient(_) => "qs",
            Identity::DsMember(..) | Identity::DsUser(_) => "ds",
        }
    }

    /// Keeps identities of different kinds apart, e.g. a QS user and a QS
    /// client with the same UUID.
    fn kind(self) -> &'static [u8] {
        match self {
            Identity::AsUser(_) | Identity::DsUser(_) => b"user",
            Identity::AsUsername(_) => b"username",
            Identity::QsUser(_) => b"qs_user",
            Identity::QsClient(_) => b"qs_client",
            Identity::DsMember(..) => b"member",
        }
    }

    fn key(self, method: RpcMethod) -> RlKey {
        let operation = RlOperation::Rpc {
            service: self.service(),
            method,
        };
        let kind = self.kind();
        match self {
            Identity::AsUser(user_id) | Identity::DsUser(user_id) => RlKey::new(
                operation,
                &[
                    kind,
                    user_id.uuid().as_bytes(),
                    user_id.domain().to_string().as_bytes(),
                ],
            ),
            Identity::AsUsername(hash) => RlKey::new(operation, &[kind, hash.as_bytes()]),
            Identity::QsUser(user_id) => {
                RlKey::new(operation, &[kind, user_id.as_uuid().as_bytes()])
            }
            Identity::QsClient(client_id) => {
                RlKey::new(operation, &[kind, client_id.as_uuid().as_bytes()])
            }
            Identity::DsMember(qgid, leaf_index) => RlKey::new(
                operation,
                &[
                    kind,
                    qgid.group_uuid().as_bytes(),
                    qgid.owning_domain().to_string().as_bytes(),
                    &leaf_index.u32().to_be_bytes(),
                ],
            ),
        }
    }
}

/// Charges one request of the gRPC `method` to `identity`.
///
/// `db` may be a transaction that already holds the group, so the request
/// needs no second connection. The charge is then undone if it rolls back.
/// Fails with `ResourceExhausted` and a `retry-after` in seconds, which clients
/// back off on.
pub(crate) async fn charge_identity(
    db: impl Acquire<'_, Database = Postgres>,
    limits: &IdentityRateLimitsSettings,
    method: RpcMethod,
    identity: Identity<'_>,
) -> Result<(), Status> {
    let key = identity.key(method);
    let now = Utc::now();
    let decision = charge(
        db,
        limits.limit(method.as_str()).window_limit(),
        &key,
        1,
        now,
    )
    .await;
    check_decision(decision, method, now)
}

/// Charges a request of `method` to `identity` without rejecting it.
///
/// For a request that failed after [`charge_identity`] on a transaction, whose
/// rollback undid the charge. Without it, failing requests would never count.
pub(crate) async fn recharge_identity(
    db: impl Acquire<'_, Database = Postgres>,
    limits: &IdentityRateLimitsSettings,
    method: RpcMethod,
    identity: Identity<'_>,
) {
    let key = identity.key(method);
    let limit = limits.limit(method.as_str()).window_limit();
    let _ = charge(db, limit, &key, 1, Utc::now()).await;
}

fn check_decision(
    decision: RlDecision,
    method: RpcMethod,
    now: DateTime<Utc>,
) -> Result<(), Status> {
    let RlDecision::Denied { retry_at } = decision else {
        return Ok(());
    };
    counter!(METRIC_REJECTED, "grpc_method" => method.as_str()).increment(1);
    let mut status = Status::resource_exhausted("Too many requests");
    if let Some(retry_at) = retry_at {
        let millis = u64::try_from((retry_at - now).num_milliseconds()).unwrap_or(0);
        let retry_after = millis.div_ceil(1000).max(1);
        status
            .metadata_mut()
            .insert("retry-after", MetadataValue::from(retry_after));
    }
    Err(status)
}

#[cfg(test)]
mod tests {
    use std::{collections::BTreeMap, time::Duration};

    use sqlx::PgPool;
    use tonic::Code;
    use uuid::Uuid;

    use crate::settings::BurstLimit;

    use super::*;

    fn limits(burst: u64) -> IdentityRateLimitsSettings {
        IdentityRateLimitsSettings {
            default: BurstLimit {
                burst,
                period: Duration::from_secs(1800),
            },
            methods: BTreeMap::new(),
        }
    }

    #[sqlx::test]
    async fn rejects_after_burst_with_retry_after(pool: PgPool) {
        let limits = limits(2);
        let client = QsClientId::from(Uuid::new_v4());
        let identity = Identity::QsClient(&client);
        for _ in 0..2 {
            charge_identity(&pool, &limits, RpcMethod::Listen, identity)
                .await
                .unwrap();
        }

        let status = charge_identity(&pool, &limits, RpcMethod::Listen, identity)
            .await
            .unwrap_err();
        assert_eq!(status.code(), Code::ResourceExhausted);
        assert!(status.details().is_empty());
        let retry_after: u64 = status
            .metadata()
            .get("retry-after")
            .unwrap()
            .to_str()
            .unwrap()
            .parse()
            .unwrap();
        // One request refills in a period.
        assert!((1..=1800).contains(&retry_after));
    }

    #[sqlx::test]
    async fn recharge_counts_a_charge_that_rolled_back(pool: PgPool) {
        let limits = limits(1);
        let qgid = QualifiedGroupId::new(Uuid::new_v4(), "localhost".parse().unwrap());
        let identity = Identity::DsMember(&qgid, LeafNodeIndex::new(0));
        let method = RpcMethod::GroupOperation;

        let mut txn = pool.begin().await.unwrap();
        charge_identity(&mut *txn, &limits, method, identity)
            .await
            .unwrap();
        txn.rollback().await.unwrap();
        recharge_identity(&pool, &limits, method, identity).await;

        charge_identity(&pool, &limits, method, identity)
            .await
            .unwrap_err();
    }

    #[sqlx::test]
    async fn identities_and_methods_have_separate_allowances(pool: PgPool) {
        let limits = limits(1);
        let uuid = Uuid::new_v4();
        let client = QsClientId::from(uuid);
        let user = QsUserId::from(uuid);
        let other = QsClientId::from(Uuid::new_v4());
        let qgid = QualifiedGroupId::new(Uuid::new_v4(), "localhost".parse().unwrap());

        for (method, identity) in [
            (RpcMethod::Listen, Identity::QsClient(&client)),
            (RpcMethod::Listen, Identity::QsUser(&user)),
            (RpcMethod::Listen, Identity::QsClient(&other)),
            (RpcMethod::DeleteClient, Identity::QsClient(&client)),
            (
                RpcMethod::SendMessage,
                Identity::DsMember(&qgid, LeafNodeIndex::new(0)),
            ),
            (
                RpcMethod::SendMessage,
                Identity::DsMember(&qgid, LeafNodeIndex::new(1)),
            ),
        ] {
            charge_identity(&pool, &limits, method, identity)
                .await
                .unwrap();
        }
        charge_identity(
            &pool,
            &limits,
            RpcMethod::Listen,
            Identity::QsClient(&client),
        )
        .await
        .unwrap_err();
    }
}
