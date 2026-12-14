// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Rate limits per gRPC method and authenticated identity.

use aircommon::identifiers::{QsClientId, QsUserId, QualifiedGroupId, UserId, UsernameHash};
use airprotos::{
    auth_service::v1::auth_service_server, delivery_service::v1::delivery_service_server,
    queue_service::v1::queue_service_server,
};
use chrono::{DateTime, Utc};
use metrics::counter;
use mls_assist::openmls::prelude::LeafNodeIndex;
use sqlx::PgConnection;
use tonic::{Status, metadata::MetadataValue};
use tracing::error;

use crate::settings::{IdentityRateLimitsSettings, WindowLimit};

use super::{RlDecision, RlKey, RlOperation, allow_on_error, charge};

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
    /// A group member at a leaf.
    ///
    /// Leaf indices are reused, so resyncing into another leaf starts with a
    /// fresh allowance.
    DsMember(&'a QualifiedGroupId, LeafNodeIndex),
    DsUser(&'a UserId),
}

impl Identity<'_> {
    /// The gRPC service the identity authenticates to, as metrics label it.
    fn grpc_service(self) -> &'static str {
        match self {
            Identity::AsUser(_) | Identity::AsUsername(_) => auth_service_server::SERVICE_NAME,
            Identity::QsUser(_) | Identity::QsClient(_) => queue_service_server::SERVICE_NAME,
            Identity::DsMember(..) | Identity::DsUser(_) => delivery_service_server::SERVICE_NAME,
        }
    }

    fn service(self) -> &'static str {
        match self {
            Identity::AsUser(_) | Identity::AsUsername(_) => "as",
            Identity::QsUser(_) | Identity::QsClient(_) => "qs",
            Identity::DsMember(..) | Identity::DsUser(_) => "ds",
        }
    }

    /// The kind of the identity, as part of its key.
    ///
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
/// `connection` is the one the request already uses, outside a transaction.
/// A failure in the database allows the request. Fails with
/// `ResourceExhausted` and a `retry-after` in seconds, which clients back off
/// on.
pub(crate) async fn charge_identity(
    connection: &mut PgConnection,
    limits: &IdentityRateLimitsSettings,
    method: RpcMethod,
    identity: Identity<'_>,
) -> Result<(), Status> {
    let key = identity.key(method);
    let now = Utc::now();
    let result = charge(connection, window_limit(limits, method), &key, 1, now).await;
    check_decision(allow_on_error(result, &key), identity, method, now)
}

/// Charges like [`charge_identity`] in a transaction, e.g. one that holds the
/// group.
///
/// Its rollback undoes the charge. A failure in the database fails the
/// request, since it aborted the transaction, which then cannot commit.
pub(crate) async fn charge_identity_in_transaction(
    txn: &mut PgConnection,
    limits: &IdentityRateLimitsSettings,
    method: RpcMethod,
    identity: Identity<'_>,
) -> Result<(), Status> {
    let key = identity.key(method);
    let now = Utc::now();
    let decision = charge(txn, window_limit(limits, method), &key, 1, now)
        .await
        .map_err(|error| {
            error!(%error, "Failed to charge rate limit bucket");
            Status::internal("database error")
        })?;
    check_decision(decision, identity, method, now)
}

/// Charges a request of `method` to `identity` without rejecting it.
///
/// For a request that failed after [`charge_identity_in_transaction`], whose
/// rollback undid the charge. Without it, failing requests would never count.
pub(crate) async fn recharge_identity(
    connection: &mut PgConnection,
    limits: &IdentityRateLimitsSettings,
    method: RpcMethod,
    identity: Identity<'_>,
) {
    let key = identity.key(method);
    let limit = window_limit(limits, method);
    if let Err(error) = charge(connection, limit, &key, 1, Utc::now()).await {
        error!(%error, "Failed to recharge rate limit bucket");
    }
}

fn window_limit(limits: &IdentityRateLimitsSettings, method: RpcMethod) -> WindowLimit {
    limits.limit(method.as_str()).window_limit()
}

fn check_decision(
    decision: RlDecision,
    identity: Identity<'_>,
    method: RpcMethod,
    now: DateTime<Utc>,
) -> Result<(), Status> {
    let RlDecision::Denied { retry_at } = decision else {
        return Ok(());
    };
    counter!(
        METRIC_REJECTED,
        "grpc_service" => identity.grpc_service(),
        "grpc_method" => method.as_str(),
    )
    .increment(1);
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

    use sqlx::{Connection, PgPool, query};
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
        let mut connection = pool.acquire().await.unwrap();
        for _ in 0..2 {
            charge_identity(&mut connection, &limits, RpcMethod::Listen, identity)
                .await
                .unwrap();
        }

        let status = charge_identity(&mut connection, &limits, RpcMethod::Listen, identity)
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

        let mut connection = pool.acquire().await.unwrap();
        let mut txn = connection.begin().await.unwrap();
        charge_identity_in_transaction(&mut txn, &limits, method, identity)
            .await
            .unwrap();
        txn.rollback().await.unwrap();
        recharge_identity(&mut connection, &limits, method, identity).await;

        charge_identity(&mut connection, &limits, method, identity)
            .await
            .unwrap_err();
    }

    #[sqlx::test]
    async fn a_database_error_allows_the_request_outside_a_transaction(pool: PgPool) {
        let client = QsClientId::from(Uuid::new_v4());
        let mut connection = pool.acquire().await.unwrap();
        let mut txn = connection.begin().await.unwrap();
        query("SELECT 1 / 0").execute(&mut *txn).await.unwrap_err();

        charge_identity(
            &mut txn,
            &limits(1),
            RpcMethod::Listen,
            Identity::QsClient(&client),
        )
        .await
        .unwrap();
    }

    #[sqlx::test]
    async fn a_database_error_fails_the_request_in_a_transaction(pool: PgPool) {
        let client = QsClientId::from(Uuid::new_v4());
        let mut connection = pool.acquire().await.unwrap();
        let mut txn = connection.begin().await.unwrap();
        query("SELECT 1 / 0").execute(&mut *txn).await.unwrap_err();

        let status = charge_identity_in_transaction(
            &mut txn,
            &limits(1),
            RpcMethod::Listen,
            Identity::QsClient(&client),
        )
        .await
        .unwrap_err();
        assert_eq!(status.code(), Code::Internal);
    }

    #[sqlx::test]
    async fn identities_and_methods_have_separate_allowances(pool: PgPool) {
        let limits = limits(1);
        let uuid = Uuid::new_v4();
        let client = QsClientId::from(uuid);
        let user = QsUserId::from(uuid);
        let other = QsClientId::from(Uuid::new_v4());
        let qgid = QualifiedGroupId::new(Uuid::new_v4(), "localhost".parse().unwrap());
        let mut connection = pool.acquire().await.unwrap();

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
            charge_identity(&mut connection, &limits, method, identity)
                .await
                .unwrap();
        }
        charge_identity(
            &mut connection,
            &limits,
            RpcMethod::Listen,
            Identity::QsClient(&client),
        )
        .await
        .unwrap_err();
    }
}
