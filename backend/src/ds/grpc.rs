// SPDX-FileCopyrightText: 2025 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

use aircommon::{
    credentials::{LeafCredential, keys::ClientVerifyingKey},
    crypto::{
        aead::keys::GroupStateEarKey,
        signatures::{
            private_keys::SignatureVerificationError,
            signable::{Verifiable, VerifiedStruct},
        },
    },
    identifiers::{self, Fqdn, QualifiedGroupId, UserId},
    messages::client_ds::{
        self, GroupBootstrapEcho, GroupOperationParams, QsQueueMessagePayload,
        UserProfileKeyUpdateParams,
    },
    mls_group_config::MAX_PAST_EPOCHS,
    time::TimeStamp,
};
use airprotos::{
    common::v1::{
        ClientMetadata, GroupClosedDetail, StatusDetails, StatusDetailsCode, status_details::Detail,
    },
    convert::{RefInto, TryRefInto},
    delivery_service::v1::{
        self, delivery_service_server::DeliveryService,
        targeted_message_payload::TargetedMessageType, *,
    },
    signed::{SignedRequest, VerifiableRequest},
    validation::{InvalidTlsExt, MissingFieldExt},
};
use chrono::Utc;
use futures_util::stream::BoxStream;
use mls_assist::{
    messages::{ApqAssistedMessageIn, AssistedMessageIn, SerializedMlsMessage},
    openmls::prelude::{GroupEpoch, GroupId, LeafNode, LeafNodeIndex, Sender, SignaturePublicKey},
};
use semver::Version;
use sqlx::{Connection, PgConnection, PgTransaction, Postgres, pool::PoolConnection};
use thiserror::Error;
use tokio::{
    sync::mpsc,
    task::{JoinError, JoinSet},
};
use tokio_stream::wrappers::ReceiverStream;
use tokio_util::task::TaskTracker;
use tonic::{Request, Response, Status, Streaming, async_trait};
use tracing::{Instrument, Span, error, field::Empty, warn};

use crate::{
    auth_service::AsConnector,
    ds::{
        client_references::ClientReferencesSnapshot,
        create_group::{
            GroupInsert, NewApqChatData, NewGroup, NewGroupLeg, NewGroupState, creator_credential,
        },
        create_group_stream,
        group_operation::ProcessedApqGroupOperation,
        group_state::MemberProfile,
    },
    errors::GroupOperationError,
    messages::intra_backend::{DsFanOutMessage, DsFanOutPayload},
    qs::QsConnector,
    rate_limiter::{
        Identity, RpcMethod, auth_failure, charge_identity, charge_identity_in_transaction,
        recharge_identity,
    },
    settings::IdentityRateLimitsSettings,
};

use super::{
    Ds, EPOCH_SNAPSHOT_EXPIRATION, WELCOME_INFO_EXPIRATION,
    delete_group::DeleteKind,
    epoch_snapshot::{DsEpochSnapshot, EpochSnapshotParts},
    group_operation::AddUsersState,
    group_state::{DsGroupState, StorableDsGroupData},
    join_connection_group::ConnectionGroupJoin,
    welcome_info::DsWelcomeInfo,
};

#[derive(Clone)]
pub struct GrpcDs<Qep: QsConnector, As: AsConnector> {
    pub(super) ds: Ds,
    qs_connector: Qep,
    as_connector: As,
    tasks: TaskTracker,
    identity_limits: IdentityRateLimitsSettings,
}

#[derive(Debug, thiserror::Error)]
enum LoadGroupStateError {
    #[error(transparent)]
    Status(Status),
    #[allow(unused)]
    #[error("Group state expired")]
    Expired,
}

impl<E: Into<Status>> From<E> for LoadGroupStateError {
    fn from(error: E) -> Self {
        Self::Status(error.into())
    }
}

async fn begin(connection: &mut PgConnection) -> Result<PgTransaction<'_>, Status> {
    connection.begin().await.map_err(|error| {
        error!(%error, "Failed to start transaction");
        Status::internal("Failed to start transaction")
    })
}

/// Best-effort cleanup of the per-epoch tables of a group.
///
/// Called after the transaction is committed, so failures here are
/// non-fatal: the next commit sweeps again.
async fn cleanup_after_commit(connection: &mut PgConnection, group_id: uuid::Uuid, new_epoch: u64) {
    super::collision_tags::delete_old(
        &mut *connection,
        group_id,
        new_epoch,
        MAX_PAST_EPOCHS as u64,
    )
    .await
    .inspect_err(|error| {
        error!(%error, "Failed to clean up old collision tags");
    })
    .ok();

    sweep_welcome_info(&mut *connection, group_id).await;
    sweep_epoch_snapshots(connection, group_id).await;
}

/// Best-effort sweep of a group's expired welcome information.
async fn sweep_welcome_info(connection: &mut PgConnection, group_id: uuid::Uuid) {
    DsWelcomeInfo::delete_expired(connection, group_id, WELCOME_INFO_EXPIRATION)
        .await
        .inspect_err(|error| {
            error!(%error, "Failed to clean up expired welcome info");
        })
        .ok();
}

/// Best-effort sweep of a group's expired epoch snapshots.
///
/// Snapshots are keyed by the T leg's group id, so only that leg is swept.
async fn sweep_epoch_snapshots(connection: &mut PgConnection, group_id: uuid::Uuid) {
    DsEpochSnapshot::delete_expired(connection, group_id, EPOCH_SNAPSHOT_EXPIRATION)
        .await
        .inspect_err(|error| {
            error!(%error, "Failed to clean up expired epoch snapshots");
        })
        .ok();
}

fn to_status(e: LoadGroupStateError) -> Status {
    match e {
        LoadGroupStateError::Status(status) => status,
        LoadGroupStateError::Expired => Status::not_found("Group state expired"),
    }
}

const MAX_CONCURRENT_FANOUTS: usize = 128;

impl<Qep: QsConnector, As: AsConnector> GrpcDs<Qep, As> {
    /// Records the pseudonym of the group on the current span.
    fn record_group(&self, qgid: &QualifiedGroupId) {
        let group = self.ds.pseudonymizer.group(&qgid.group_uuid());
        Span::current().record("group", tracing::field::display(group));
    }

    pub fn new(ds: Ds, qs_connector: Qep, as_connector: As, tasks: TaskTracker) -> Self {
        Self {
            ds,
            qs_connector,
            as_connector,
            tasks,
            identity_limits: IdentityRateLimitsSettings::default(),
        }
    }

    /// Sets the limits per gRPC method and authenticated identity.
    pub fn with_identity_limits(mut self, limits: IdentityRateLimitsSettings) -> Self {
        self.identity_limits = limits;
        self
    }

    async fn acquire_connection(&self) -> Result<PoolConnection<Postgres>, Status> {
        self.ds.db_pool.acquire().await.map_err(|error| {
            error!(%error, "Failed to acquire DB connection");
            Status::internal("Failed to acquire DB connection")
        })
    }

    /// Charges a failed request again, as its rollback undid its charge.
    ///
    /// `charged` is who the request was charged to on a group transaction, and
    /// `connection` is the one the transaction ran on.
    async fn recharge_member(
        &self,
        connection: &mut PgConnection,
        method: RpcMethod,
        charged: Option<(QualifiedGroupId, LeafNodeIndex)>,
    ) {
        if let Some((qgid, sender_index)) = charged {
            recharge_identity(
                connection,
                &self.identity_limits,
                method,
                Identity::DsMember(&qgid, sender_index),
            )
            .await;
        }
    }

    /// Loads encrypted group state from the database and decrypts it.
    ///
    /// If the group state has expired, the group is deleted and not found is returned.
    async fn load_group_state<const LOADED_FOR_UPDATE: bool>(
        &self,
        connection: &mut PgConnection,
        qgid: &QualifiedGroupId,
        ear_key: &GroupStateEarKey,
    ) -> Result<(StorableDsGroupData<LOADED_FOR_UPDATE>, DsGroupState), LoadGroupStateError> {
        let group_data = StorableDsGroupData::load(&mut *connection, qgid)
            .await?
            .ok_or(GroupNotFoundError)?;
        // Group state expiration is disabled for now
        //if group_data.has_expired() {
        //    warn!(%qgid, "Group state has expired, deleting group");
        //    StorableDsGroupData::<true>::delete(connection, qgid)
        //        .await
        //        .map_err(|error| {
        //            error!(%error, "Failed to delete expired group");
        //            Status::internal("Failed to delete expired group")
        //        })?;
        //    return Err(LoadGroupStateError::Expired);
        //}
        let group_state = DsGroupState::decrypt(&group_data.encrypted_group_state, ear_key)?;
        group_state.warn_about_unprofiled_leaves(self.ds.pseudonymizer.group(&qgid.group_uuid()));

        Ok((group_data, group_state))
    }

    async fn load_group_state_for_update(
        &self,
        connection: &mut PgTransaction<'_>,
        qgid: &QualifiedGroupId,
        ear_key: &GroupStateEarKey,
    ) -> Result<(StorableDsGroupData<true>, DsGroupState), LoadGroupStateError> {
        self.load_group_state::<true>(connection, qgid, ear_key)
            .await
    }

    /// Loads the group state for update inside `txn`, returning the (owned) transaction alongside
    /// the state on success.
    ///
    /// If the group state has expired, it has already been deleted; the transaction is committed to
    /// persist the deletion and [`Status::not_found()`] is returned. A group with a tombstone
    /// takes no further updates and returns [`Status::not_found()`] as well.
    async fn load_for_update_or_not_found<'a>(
        &self,
        mut txn: PgTransaction<'a>,
        qgid: &QualifiedGroupId,
        ear_key: &GroupStateEarKey,
    ) -> Result<(PgTransaction<'a>, DsGroupState, StorableDsGroupData<true>), Status> {
        match self
            .load_group_state_for_update(&mut txn, qgid, ear_key)
            .await
        {
            Ok((group_data, group_state)) => {
                ensure_no_tombstone(&group_state)?;
                Ok((txn, group_state, group_data))
            }
            Err(LoadGroupStateError::Expired) => {
                // The group state has expired and has already been deleted.
                // Commit the transaction and return not found.
                txn.commit().await.map_err(|error| {
                    error!(%error, "Failed to commit transaction");
                    Status::internal("Failed to commit transaction")
                })?;
                Err(Status::not_found("Group state expired"))
            }
            Err(LoadGroupStateError::Status(status)) => Err(status),
        }
    }

    async fn load_group_state_immutable(
        &self,
        qgid: &QualifiedGroupId,
        ear_key: &GroupStateEarKey,
    ) -> Result<(StorableDsGroupData<false>, DsGroupState), LoadGroupStateError> {
        let mut connection = self.acquire_connection().await?;
        self.load_group_state::<false>(&mut connection, qgid, ear_key)
            .await
    }

    /// Loads the T group state and optional PQ group state.
    ///
    /// The `pq_qgid` function is called with the T group state to resolve the optional PQ group id.
    ///
    /// Both states are loaded within the same DB transaction (with the shared `ear_key`) so that
    /// external-commit callers see a consistent snapshot across both legs of an APQ group.
    async fn load_group_state_immutable_pair(
        &self,
        qgid: &QualifiedGroupId,
        pq_qgid: impl FnOnce(&DsGroupState) -> Result<Option<QualifiedGroupId>, Status>,
        ear_key: &GroupStateEarKey,
    ) -> Result<(DsGroupState, Option<DsGroupState>), LoadGroupStateError> {
        let mut txn = self
            .ds
            .db_pool
            .begin_with("BEGIN ISOLATION LEVEL REPEATABLE READ")
            .await
            .map_err(|error| {
                error!(%error, "Failed to start transaction");
                Status::internal("Failed to start transaction")
            })?;
        let (_, group_state) = self
            .load_group_state::<false>(&mut txn, qgid, ear_key)
            .await?;
        let pq_group_state = match pq_qgid(&group_state)? {
            Some(pq_qgid) => {
                let (_, pq_group_state) = self
                    .load_group_state::<false>(&mut txn, &pq_qgid, ear_key)
                    .await?;
                Some(pq_group_state)
            }
            None => None,
        };
        Ok((group_state, pq_group_state))
    }

    /// Fans out a message to the given clients (concurrently).
    ///
    /// The parallelism is limited by a constant. Logs failures but does not
    /// fail the whole operation.
    async fn fan_out_message(
        &self,
        fan_out_payload: impl Into<DsFanOutPayload>,
        destination_clients: impl IntoIterator<Item = identifiers::QsReference>,
        suppress_notifications: bool,
        broadcast_to_all_client_queues: bool,
    ) -> TimeStamp {
        let fan_out_payload = fan_out_payload.into();
        let timestamp = fan_out_payload.timestamp();

        let mut join_set: JoinSet<Result<(), <Qep as QsConnector>::EnqueueError>> = JoinSet::new();
        for client_reference in destination_clients {
            while MAX_CONCURRENT_FANOUTS <= join_set.len() {
                join_set
                    .join_next()
                    .await
                    .expect("logic error")
                    .map_err(DistributeMessageError::Join)
                    .and_then(|result| result.map_err(DistributeMessageError::Connector))
                    .inspect_err(|error| error!(%error, "Failed to dispatch message"))
                    .ok();
            }
            join_set.spawn(self.qs_connector.dispatch(DsFanOutMessage {
                payload: fan_out_payload.clone(),
                client_reference,
                suppress_notifications: suppress_notifications.into(),
                broadcast_to_all_client_queues: broadcast_to_all_client_queues.into(),
                virtual_client_hint: None,
            }));
        }

        while let Some(result) = join_set.join_next().await {
            result
                .map_err(DistributeMessageError::Join)
                .and_then(|result| result.map_err(DistributeMessageError::Connector))
                .inspect_err(|error| error!(%error, "Failed to dispatch message"))
                .ok();
        }

        timestamp
    }

    /// Fans out a message to the given clients (concurrently) without
    /// triggering notifications.
    ///
    /// The parallelism is limited by a constant. Logs failures but does not
    /// fail the whole operation.
    async fn fan_out_message_without_notifications(
        &self,
        fan_out_payload: impl Into<DsFanOutPayload>,
        destination_clients: impl IntoIterator<Item = identifiers::QsReference>,
        broadcast_to_all_client_queues: bool,
    ) -> TimeStamp {
        self.fan_out_message(
            fan_out_payload,
            destination_clients,
            true,
            broadcast_to_all_client_queues,
        )
        .await
    }

    async fn encrypt_and_persist(
        &self,
        txn: &mut PgTransaction<'_>,
        mut group_data: StorableDsGroupData<true>,
        mut group_state: DsGroupState,
        ear_key: &GroupStateEarKey,
    ) -> Result<(), Status> {
        let group_id = group_data.group_uuid();

        if group_state.is_marked_for_deletion() {
            StorableDsGroupData::<true>::delete(txn.as_mut(), group_id)
                .await
                .map_err(|error| {
                    error!(%error, "Failed to delete group state");
                    Status::internal("Failed to delete group state")
                })?;
            return Ok(());
        }

        group_state
            .write_staged_welcome_infos(txn, group_id, ear_key)
            .await?;
        group_state
            .write_staged_epoch_snapshot(txn, group_id, ear_key)
            .await?;

        let encrypted_group_state = group_state.encrypt(ear_key)?;
        group_data.encrypted_group_state = encrypted_group_state;
        group_data.update(txn).await.map_err(|error| {
            error!(%error, "Failed to update group state");
            Status::internal("Failed to update group state")
        })?;

        Ok(())
    }

    /// The same as `update_group_state`, but does not perform any verification
    /// of the request.
    ///
    /// The transaction runs on `connection`. `f` also gets the connection of
    /// the transaction.
    #[tracing::instrument(level = "info", skip_all, fields(group = Empty))]
    async fn update_group_state_without_verification<T: Send>(
        &self,
        connection: &mut PgConnection,
        qgid: &QualifiedGroupId,
        ear_key: &GroupStateEarKey,
        f: impl AsyncFnOnce(
            &mut DsGroupState,
            &mut StorableDsGroupData<true>,
            &mut PgConnection,
        ) -> Result<T, Status>,
    ) -> Result<T, Status> {
        self.record_group(qgid);

        let txn = begin(connection).await?;
        let (mut txn, mut group_state, mut group_data) = self
            .load_for_update_or_not_found(txn, qgid, ear_key)
            .await?;

        let value = f(&mut group_state, &mut group_data, &mut txn).await?;
        let new_epoch = group_state.group().epoch().as_u64();
        // These callers never reach a new epoch a Welcome could refer to, so the welcome info
        // outbox only ever carries migrated legacy entries. The epoch snapshot outbox is filled by
        // a bootstrap-carrying join.
        self.encrypt_and_persist(&mut txn, group_data, group_state, ear_key)
            .await?;

        txn.commit().await.map_err(|error| {
            error!(%error, "Failed to commit transaction");
            Status::internal("Failed to commit transaction")
        })?;

        cleanup_after_commit(connection, qgid.group_uuid(), new_epoch).await;

        Ok(value)
    }

    /// Enqueue the echo of an accepted creation or bootstrap-carrying join to
    /// every client queue of the acting user.
    pub(super) async fn dispatch_group_bootstrap_echo(
        &self,
        echo: QsQueueMessagePayload,
        acting_client: identifiers::QsReference,
    ) {
        self.fan_out_message_without_notifications(echo, [acting_client], true)
            .await;
    }

    /// Verifies the given request and applies the necessary changes to the
    /// group state.
    ///
    /// This function loads the group state for update, calls the provided async
    /// function with the group state and the storable group data, and then
    /// persists any changes to the database. The transaction is committed if
    /// the function returns `Ok`, and rolled back if the function returns
    /// `Err`.
    ///
    /// If the group state has expired, it is deleted and not found is returned.
    #[tracing::instrument(level = "info", skip_all, fields(group = Empty, sender = Empty))]
    async fn update_group_state<R, P, T: Send, const TAG: u32>(
        &self,
        method: RpcMethod,
        request: SignedRequest<R, TAG>,
        sender_index: Option<LeafNodeIndex>,
        f: impl AsyncFnOnce(LeafVerificationData<P, true>) -> Result<T, Status>,
    ) -> Result<T, Status>
    where
        R: WithGroupStateEarKey + WithMessage + VerifiableRequest,
        P: VerifiedStruct<SignedRequest<R, TAG>>,
    {
        let mut connection = self.acquire_connection().await?;
        let mut charged = None;
        let result = self
            .update_group_state_charged(
                &mut connection,
                method,
                request,
                sender_index,
                f,
                &mut charged,
            )
            .await;
        if result.is_err() {
            self.recharge_member(&mut connection, method, charged).await;
        }
        result
    }

    /// Body of [`Self::update_group_state`].
    ///
    /// Sets `charged` to the sender once the request is charged to it.
    async fn update_group_state_charged<R, P, T: Send, const TAG: u32>(
        &self,
        connection: &mut PgConnection,
        method: RpcMethod,
        request: SignedRequest<R, TAG>,
        sender_index: Option<LeafNodeIndex>,
        f: impl AsyncFnOnce(LeafVerificationData<P, true>) -> Result<T, Status>,
        charged: &mut Option<(QualifiedGroupId, LeafNodeIndex)>,
    ) -> Result<T, Status>
    where
        R: WithGroupStateEarKey + WithMessage + VerifiableRequest,
        P: VerifiedStruct<SignedRequest<R, TAG>>,
    {
        let ear_key = request.inner().ear_key()?;
        let message = request.inner().message()?;
        let qgid = message.validated_qgid(self.ds.own_domain())?;
        self.record_group(&qgid);

        let txn = begin(connection).await?;
        let (mut txn, mut group_state, group_data) = self
            .load_for_update_or_not_found(txn, &qgid, &ear_key)
            .await?;

        let (payload, sender_index, message) = verify_message(request, &group_state, sender_index)?;
        Span::current().record("sender", sender_index.u32());
        charge_identity_in_transaction(
            &mut txn,
            &self.identity_limits,
            method,
            Identity::DsMember(&qgid, sender_index),
        )
        .await?;
        *charged = Some((qgid.clone(), sender_index));

        let verification_data = LeafVerificationData {
            ear_key: &ear_key,
            group_state: &mut group_state,
            sender_index,
            payload,
            message,
        };

        let value = f(verification_data).await?;

        let new_epoch = group_state.group().epoch().as_u64();
        self.encrypt_and_persist(&mut txn, group_data, group_state, &ear_key)
            .await?;

        txn.commit().await.map_err(|error| {
            error!(%error, "Failed to commit transaction");
            Status::internal("Failed to commit transaction")
        })?;

        cleanup_after_commit(connection, qgid.group_uuid(), new_epoch).await;

        Ok(value)
    }

    /// Verifies the given request and applies the necessary changes to the group state.
    ///
    /// This function loads the group state of the T and PQ group for update, calls the provided
    /// async function with the group state and the storable group data, and then persists any
    /// changes to the database. The transaction is committed if the function returns `Ok`, and
    /// rolled back if the function returns `Err`.
    ///
    /// If the group state has expired, it is deleted and [`Status::not_found()`] is returned.
    #[tracing::instrument(level = "info", skip_all, fields(group = Empty, sender = Empty))]
    async fn update_apq_group_state<R, P, T: Send, const TAG: u32>(
        &self,
        method: RpcMethod,
        request: SignedRequest<R, TAG>,
        sender_index: Option<LeafNodeIndex>,
        f: impl AsyncFnOnce(ApqVerificationData<'_, P>) -> Result<ApqFanOut<T>, Status>,
    ) -> Result<T, Status>
    where
        R: WithGroupStateEarKey + WithApqMessage + VerifiableRequest,
        P: VerifiedStruct<SignedRequest<R, TAG>>,
    {
        let mut connection = self.acquire_connection().await?;
        let mut charged = None;
        let result = self
            .update_apq_group_state_charged(
                &mut connection,
                method,
                request,
                sender_index,
                f,
                &mut charged,
            )
            .await;
        let committed = match result {
            Ok(committed) => committed,
            Err(error) => {
                self.recharge_member(&mut connection, method, charged).await;
                return Err(error);
            }
        };
        // Not held during the fan out
        drop(connection);

        let ApqCommitted {
            fan_out:
                ApqFanOut {
                    broadcast: (qs_payload, destination_clients),
                    individual,
                    value,
                },
            broadcast_to_all_client_queues,
            t_group_id,
            t_new_epoch,
            pq_group_id,
        } = committed;
        self.fan_out_message_without_notifications(
            qs_payload,
            destination_clients,
            broadcast_to_all_client_queues,
        )
        .await;
        for message in individual {
            if let Err(error) = self
                .qs_connector
                .dispatch(message)
                .await
                .map_err(DistributeMessageError::Connector)
            {
                error!(%error, "Failed to dispatch message");
            };
        }

        // The request is committed, so a failed cleanup only waits for the
        // next commit.
        if let Ok(mut connection) = self.acquire_connection().await {
            cleanup_after_commit(&mut connection, t_group_id, t_new_epoch).await;
            sweep_welcome_info(&mut connection, pq_group_id).await;
        }

        Ok(value)
    }

    /// Body of [`Self::update_apq_group_state`] up to the commit.
    ///
    /// Sets `charged` to the sender once the request is charged to it.
    async fn update_apq_group_state_charged<R, P, T: Send, const TAG: u32>(
        &self,
        connection: &mut PgConnection,
        method: RpcMethod,
        request: SignedRequest<R, TAG>,
        sender_index: Option<LeafNodeIndex>,
        f: impl AsyncFnOnce(ApqVerificationData<'_, P>) -> Result<ApqFanOut<T>, Status>,
        charged: &mut Option<(QualifiedGroupId, LeafNodeIndex)>,
    ) -> Result<ApqCommitted<T>, Status>
    where
        R: WithGroupStateEarKey + WithApqMessage + VerifiableRequest,
        P: VerifiedStruct<SignedRequest<R, TAG>>,
    {
        let ear_key = request.inner().ear_key()?;
        let message = request.inner().apq_message()?;

        let t_qgid = message.t_message.validated_qgid(self.ds.own_domain())?;
        let pq_qgid = message.pq_message.validated_qgid(self.ds.own_domain())?;
        self.record_group(&t_qgid);

        let txn = begin(connection).await?;

        let (txn, mut t_group_state, t_group_data) = self
            .load_for_update_or_not_found(txn, &t_qgid, &ear_key)
            .await?;
        let (mut txn, mut pq_group_state, pq_group_data) = self
            .load_for_update_or_not_found(txn, &pq_qgid, &ear_key)
            .await?;
        check_apq_info(&t_group_state, &pq_group_state, &message)?;

        let (payload, t_sender_index) =
            resolve_and_verify(request, &message.t_message, &t_group_state, sender_index)?;
        Span::current().record("sender", t_sender_index.u32());
        charge_identity_in_transaction(
            &mut txn,
            &self.identity_limits,
            method,
            Identity::DsMember(&t_qgid, t_sender_index),
        )
        .await?;
        *charged = Some((t_qgid.clone(), t_sender_index));

        // Check that the T/PQ indices and signature keys match
        let pq_sender_index = match sender_index {
            Some(index) => index,
            None => match message.pq_message.sender().ok_or_missing_field("sender")? {
                Sender::Member(index) => *index,
                _ => {
                    return Err(Status::invalid_argument(
                        "unexpected pq sender: expected member",
                    ));
                }
            },
        };
        if t_sender_index != pq_sender_index {
            return Err(Status::invalid_argument(
                "t and pq sender indices do not match",
            ));
        }
        let t_sender = t_group_state
            .group()
            .leaf(t_sender_index)
            .ok_or(Status::invalid_argument("unknown sender"))?;
        let pq_sender = pq_group_state
            .group()
            .leaf(pq_sender_index)
            .ok_or(Status::invalid_argument("unknown PQ sender"))?;
        if t_sender.signature_key() != pq_sender.signature_key() {
            return Err(Status::invalid_argument(
                "t and pq credentials do not match",
            ));
        }
        let broadcast_to_all_client_queues = t_group_state.broadcast_to_all_client_queues();

        // Process group operation
        let fan_out = f(ApqVerificationData {
            payload,
            t_group_state: &mut t_group_state,
            pq_group_state: &mut pq_group_state,
            message,
            t_sender_index,
            ear_key: &ear_key,
        })
        .await?;

        // Persist and commit the DS state
        let t_new_epoch = t_group_state.group().epoch().as_u64();
        self.encrypt_and_persist(&mut txn, t_group_data, t_group_state, &ear_key)
            .await?;
        self.encrypt_and_persist(&mut txn, pq_group_data, pq_group_state, &ear_key)
            .await?;
        txn.commit().await.map_err(|error| {
            error!(%error, "Failed to commit transaction");
            Status::internal("Failed to commit transaction")
        })?;

        Ok(ApqCommitted {
            fan_out,
            broadcast_to_all_client_queues,
            t_group_id: t_qgid.group_uuid(),
            t_new_epoch,
            pq_group_id: pq_qgid.group_uuid(),
        })
    }

    /// The same as `update_apq_group_state`, but does not perform any verification of the request
    /// beyond the `ApqInfo` consistency of the two legs and the messages.
    ///
    /// Both qualified group ids are taken from the messages, which are then handed to `f` together
    /// with the loaded group states.
    #[tracing::instrument(level = "info", skip_all, fields(group = Empty))]
    async fn update_apq_group_state_without_verification<T: Send>(
        &self,
        ear_key: &GroupStateEarKey,
        message: ApqAssistedMessageIn,
        f: impl AsyncFnOnce(
            &mut DsGroupState,
            &mut DsGroupState,
            ApqAssistedMessageIn,
        ) -> Result<T, Status>,
    ) -> Result<T, Status> {
        let t_qgid = message.t_message.validated_qgid(self.ds.own_domain())?;
        let pq_qgid = message.pq_message.validated_qgid(self.ds.own_domain())?;
        self.record_group(&t_qgid);

        let mut connection = self.acquire_connection().await?;
        let txn = begin(&mut connection).await?;
        let (txn, mut t_group_state, t_group_data) = self
            .load_for_update_or_not_found(txn, &t_qgid, ear_key)
            .await?;
        let (mut txn, mut pq_group_state, pq_group_data) = self
            .load_for_update_or_not_found(txn, &pq_qgid, ear_key)
            .await?;
        check_apq_info(&t_group_state, &pq_group_state, &message)?;

        let value = f(&mut t_group_state, &mut pq_group_state, message).await?;

        let t_new_epoch = t_group_state.group().epoch().as_u64();
        self.encrypt_and_persist(&mut txn, t_group_data, t_group_state, ear_key)
            .await?;
        self.encrypt_and_persist(&mut txn, pq_group_data, pq_group_state, ear_key)
            .await?;
        txn.commit().await.map_err(|error| {
            error!(%error, "Failed to commit transaction");
            Status::internal("Failed to commit transaction")
        })?;

        cleanup_after_commit(&mut connection, t_qgid.group_uuid(), t_new_epoch).await;
        sweep_welcome_info(&mut connection, pq_qgid.group_uuid()).await;

        Ok(value)
    }

    /// Returns the key the AS stores for `user_id`, or `None` for an unknown
    /// user.
    pub(super) async fn load_client_verifying_key(
        &self,
        user_id: &UserId,
    ) -> Result<Option<ClientVerifyingKey>, Status> {
        self.as_connector
            .client_verifying_key(user_id)
            .await
            .map_err(|error| {
                error!(%error, "failed to load client verifying key from AS");
                Status::internal("failed to load client verifying key")
            })
    }

    pub(super) fn verify_client_version(
        &self,
        client_metadata: Option<&ClientMetadata>,
    ) -> Result<Option<Version>, Status> {
        let verified = self
            .ds
            .version_policy
            .verify_client_version(client_metadata, Utc::now())?;
        Ok(verified.version)
    }
}

/// Rejects an operation on a group whose context carries a tombstone. Reads
/// stay possible, so that members that missed the tombstone still learn about
/// it when they resync.
///
/// The status is `NotFound`, which clients without the group closed detail
/// treat as a gone group.
pub(super) fn ensure_no_tombstone(group_state: &DsGroupState) -> Result<(), Status> {
    if group_state.has_tombstone() {
        let status = StatusDetails {
            code: StatusDetailsCode::GroupClosed.into(),
            detail: Some(Detail::GroupClosed(GroupClosedDetail {})),
        }
        .to_status(tonic::Code::NotFound, "Group is closed");
        return Err(status);
    }
    Ok(())
}

/// Resolves the PQ leg's group id from the T group's `ApqInfo`, `None` for a T group.
fn apq_pq_qgid(group_state: &DsGroupState) -> Result<Option<QualifiedGroupId>, Status> {
    group_state
        .apq_info()
        .map(|apq_info| {
            QualifiedGroupId::try_from(&apq_info.pq_session_group_id).map_err(|error| {
                error!(%error, "Invalid PQ group id in ApqInfo");
                Status::internal("Invalid PQ group id in ApqInfo")
            })
        })
        .transpose()
}

/// Checks that both legs carry the same `ApqInfo` and that each message addresses its leg's session
/// group.
fn check_apq_info(
    t_group_state: &DsGroupState,
    pq_group_state: &DsGroupState,
    message: &ApqAssistedMessageIn,
) -> Result<(), Status> {
    let t_apq_info = t_group_state
        .apq_info()
        .ok_or_else(|| Status::failed_precondition("Missing APQ info on T group"))?;
    let pq_apq_info = pq_group_state
        .apq_info()
        .ok_or_else(|| Status::failed_precondition("Missing APQ info on PQ group"))?;

    if t_apq_info.group_id() != pq_apq_info.group_id() {
        return Err(Status::failed_precondition(
            "T and PQ group IDs do not match",
        ));
    }
    if message.t_message.group_id() != &t_apq_info.t_session_group_id {
        return Err(Status::failed_precondition(
            "T message group ID does not match T APQ group ID",
        ));
    }
    if message.pq_message.group_id() != &pq_apq_info.pq_session_group_id {
        return Err(Status::failed_precondition(
            "PQ message group ID does not match PQ APQ group ID",
        ));
    }
    Ok(())
}

fn verify_message<R, P, const TAG: u32>(
    request: SignedRequest<R, TAG>,
    group_state: &DsGroupState,
    sender_index: Option<LeafNodeIndex>,
) -> Result<(P, LeafNodeIndex, AssistedMessageIn), Status>
where
    R: WithMessage + VerifiableRequest,
    P: VerifiedStruct<SignedRequest<R, TAG>>,
{
    let message = request.inner().message()?;
    let (payload, sender_index) = resolve_and_verify(request, &message, group_state, sender_index)?;
    Ok((payload, sender_index, message))
}

/// Resolves the sender leaf or `message` and verifies request signature against the leaf signature
/// key.
fn resolve_and_verify<R, P>(
    request: R,
    message: &AssistedMessageIn,
    group_state: &DsGroupState,
    sender_index: Option<LeafNodeIndex>,
) -> Result<(P, LeafNodeIndex), Status>
where
    R: Verifiable,
    P: VerifiedStruct<R>,
{
    let sender_index = sender_index.map(Ok).unwrap_or_else(|| {
        match *message.sender().ok_or_missing_field("sender")? {
            Sender::Member(sender_index) => Ok(sender_index),
            _ => Err(Status::invalid_argument(
                "unexpected sender: expected member",
            )),
        }
    })?;
    let sender_key = sender_verifying_key(group_state, sender_index)?;
    let payload: P = request.verify(&sender_key).map_err(InvalidSignature)?;
    Ok((payload, sender_index))
}

/// The leaf at `sender_index` and its credential.
fn sender_leaf(
    group_state: &DsGroupState,
    sender_index: LeafNodeIndex,
) -> Result<(&LeafNode, LeafCredential), Status> {
    let leaf = group_state
        .group()
        .leaf(sender_index)
        .ok_or_else(|| Status::invalid_argument("unknown sender"))?;
    let credential = LeafCredential::from_credential(leaf.credential())
        .map_err(|_| Status::invalid_argument("invalid credential"))?;
    Ok((leaf, credential))
}

/// The key that authenticates requests from `leaf`.
///
/// User credentials embed the user's verifying key. Self-group credentials carry no key
/// material, so requests are verified against the leaf's own MLS signature key, which is
/// unique per client.
fn leaf_verifying_key(leaf: &LeafNode, credential: &LeafCredential) -> ClientVerifyingKey {
    match credential {
        LeafCredential::User(credential) => credential.verifying_key().clone(),
        LeafCredential::SelfGroup(_) => {
            ClientVerifyingKey::from_bytes(leaf.signature_key().as_slice().to_vec())
        }
    }
}

/// The key that authenticates requests from the leaf at `sender_index`.
fn sender_verifying_key(
    group_state: &DsGroupState,
    sender_index: LeafNodeIndex,
) -> Result<ClientVerifyingKey, Status> {
    let (leaf, credential) = sender_leaf(group_state, sender_index)?;
    Ok(leaf_verifying_key(leaf, &credential))
}

/// The key that authenticates requests from the leaf at `sender_index`, and the leaf's user, or
/// `None` for a self-group leaf with an unsigned credential, which names no user.
pub(super) fn sender_identity(
    group_state: &DsGroupState,
    sender_index: LeafNodeIndex,
) -> Result<(ClientVerifyingKey, Option<UserId>), Status> {
    let (leaf, credential) = sender_leaf(group_state, sender_index)?;
    let verifying_key = leaf_verifying_key(leaf, &credential);
    let user_id = match credential {
        LeafCredential::User(credential) => Some(credential.user_id().clone()),
        // The DS authenticates a signed payload against the key the AS stores for its user before
        // the leaf enters the group, so the payload's user ID can be trusted here.
        LeafCredential::SelfGroup(credential) => match credential.unverified_payload() {
            Ok(payload) => payload.map(|payload| payload.user_id().clone()),
            Err(error) => {
                warn!(%error, "Invalid self-group credential");
                return Err(Status::invalid_argument("invalid credential"));
            }
        },
    };
    Ok((verifying_key, user_id))
}

/// Extracted data in leaf verification
struct LeafVerificationData<'a, P, const LOADED_FOR_UPDATE: bool> {
    ear_key: &'a GroupStateEarKey,
    group_state: &'a mut DsGroupState,
    sender_index: LeafNodeIndex,
    payload: P,
    message: AssistedMessageIn,
}

struct ApqVerificationData<'a, P> {
    payload: P,
    t_group_state: &'a mut DsGroupState,
    pq_group_state: &'a mut DsGroupState,
    message: ApqAssistedMessageIn,
    t_sender_index: LeafNodeIndex,
    ear_key: &'a GroupStateEarKey,
}

/// A committed APQ group update, with what is left to do after the commit.
struct ApqCommitted<T> {
    fan_out: ApqFanOut<T>,
    broadcast_to_all_client_queues: bool,
    t_group_id: uuid::Uuid,
    t_new_epoch: u64,
    pq_group_id: uuid::Uuid,
}

struct ApqFanOut<T> {
    broadcast: (QsQueueMessagePayload, Vec<identifiers::QsReference>),
    individual: Vec<DsFanOutMessage>,
    value: T,
}

/// The echo of a new group to all of the creator's clients.
pub(super) struct CreationEcho {
    epoch: GroupEpoch,
    snapshot: Option<DsEpochSnapshot>,
    pub(super) echo: QsQueueMessagePayload,
}

impl CreationEcho {
    pub(super) fn new(
        group_state: &DsGroupState,
        group_id: GroupId,
        pq: Option<(GroupId, &DsGroupState)>,
        group_bootstrap: Option<Vec<u8>>,
    ) -> Result<Self, Status> {
        let (pq_group_id, pq_group_state) = pq.unzip();
        let snapshot = group_bootstrap
            .as_ref()
            .map(|group_bootstrap| {
                Self::bootstrap_snapshot(group_state, pq_group_state, group_bootstrap)
            })
            .transpose()?;

        let epoch = group_state.group().epoch();
        let echo = QsQueueMessagePayload::group_creation_echo(GroupBootstrapEcho {
            group_id,
            pq_group_id,
            epoch,
            timestamp: TimeStamp::now(),
            group_bootstrap: group_bootstrap.unwrap_or_default(),
        })
        .tls_failed("group creation echo")?;

        Ok(Self {
            epoch,
            snapshot,
            echo,
        })
    }

    /// The snapshot for the creator's siblings.
    fn bootstrap_snapshot(
        group_state: &DsGroupState,
        pq_group_state: Option<&DsGroupState>,
        group_bootstrap: &[u8],
    ) -> Result<DsEpochSnapshot, Status> {
        // An empty bootstrap would read as a bare receipt.
        if group_bootstrap.is_empty() {
            return Err(Status::invalid_argument("empty group bootstrap"));
        }
        // Only a virtual client has siblings to echo to.
        if !group_state.leaf_is_virtual_client(LeafNodeIndex::new(0)) {
            return Err(Status::invalid_argument(
                "group bootstrap requires a virtual-client creator leaf",
            ));
        }
        // The legs share a signature key, but being a virtual client is a leaf
        // extension, so the check above says nothing about the PQ leaf.
        if pq_group_state.is_some_and(|pq| !pq.leaf_is_virtual_client(LeafNodeIndex::new(0))) {
            return Err(Status::invalid_argument(
                "group bootstrap requires a virtual-client PQ creator leaf",
            ));
        }

        Ok(match pq_group_state {
            Some(pq_group_state) => group_state.epoch_snapshot().with_pq_leg(
                pq_group_state.group().group_info().clone(),
                pq_group_state.group().export_ratchet_tree(),
            ),
            None => group_state.epoch_snapshot(),
        })
    }

    /// Stores the bootstrap snapshot, if there is one.
    pub(super) async fn store(
        &self,
        txn: &mut PgTransaction<'_>,
        group_id: uuid::Uuid,
        ear_key: &GroupStateEarKey,
    ) -> Result<(), Status> {
        if let Some(snapshot) = &self.snapshot {
            snapshot
                .encrypt_and_store(txn, group_id, self.epoch, ear_key)
                .await?;
        }
        Ok(())
    }
}

/// The echo of an accepted connection-group join to the joiner's siblings.
fn connection_group_join_echo(
    group_bootstrap: Option<Vec<u8>>,
    snapshot_epoch: Option<GroupEpoch>,
    group_id: GroupId,
    pq_group_id: Option<GroupId>,
) -> Result<Option<QsQueueMessagePayload>, Status> {
    let (group_bootstrap, epoch) = match (group_bootstrap, snapshot_epoch) {
        (Some(group_bootstrap), Some(epoch)) => (group_bootstrap, epoch),
        (None, None) => return Ok(None),
        (Some(_), None) => {
            return Err(Status::invalid_argument(
                "group bootstrap requires a virtual-client joiner leaf",
            ));
        }
        (None, Some(_)) => {
            return Err(Status::invalid_argument(
                "virtual-client joiner without a group bootstrap",
            ));
        }
    };
    let echo = QsQueueMessagePayload::group_join_echo(GroupBootstrapEcho {
        group_id,
        pq_group_id,
        epoch,
        timestamp: TimeStamp::now(),
        group_bootstrap,
    })
    .tls_failed("group join echo")?;
    Ok(Some(echo))
}

#[async_trait]
impl<Qep: QsConnector + Clone, As: AsConnector + Clone> DeliveryService for GrpcDs<Qep, As> {
    async fn request_group_id(
        &self,
        request: Request<RequestGroupIdRequest>,
    ) -> Result<Response<RequestGroupIdResponse>, Status> {
        let request = request.into_inner();
        self.verify_client_version(request.client_metadata.as_ref())?;
        let (qgid, pq_qgid) = self.ds.request_group_ids(request.request_pq_group_id)?;

        let group_profile_provisioning = match request.group_profile_size {
            // Requests for group ids are unauthenticated, so nobody can be
            // charged for the profile.
            Some(group_profile_size) => {
                self.provision_group_profile(group_profile_size, None)
                    .await?
            }
            None => None,
        };

        Ok(Response::new(RequestGroupIdResponse {
            group_id: Some(qgid.ref_into()),
            pq_group_id: pq_qgid.map(|id| id.ref_into()),
            group_profile_provisioning,
        }))
    }

    async fn create_group(
        &self,
        request: Request<SignedRequest<CreateGroupRequest>>,
    ) -> Result<Response<CreateGroupResponse>, Status> {
        let request = request.into_inner();

        // First use the unverified payload. It is verified below against the creator's user
        // credential.
        let payload = request
            .inner()
            .payload
            .as_ref()
            .ok_or_missing_field("payload")?;
        self.verify_client_version(payload.client_metadata.as_ref())?;

        let NewGroup {
            qgid,
            ear_key,
            provider,
            group,
        } = self.new_group(payload)?;

        let credential = creator_credential(&group, payload.creator_user_credential.as_ref())?;

        // Now we can verify the payload
        let payload: CreateGroupPayload = request
            .verify(credential.verifying_key())
            .map_err(InvalidSignature)?;
        self.as_connector
            .authenticate_user_credential(&credential)
            .await
            .map_err(auth_failure)?;

        // Only after authentication, so a forged request cannot spend another
        // user's allowance.
        self.consume_creation_allowance(credential.user_id())
            .await?;

        let reserved_group_id = self
            .ds
            .claim_reserved_group_id(qgid.group_uuid())
            .ok_or_else(|| Status::invalid_argument("unreserved group id"))?;

        let NewGroupState {
            group_state,
            creator_client_reference,
            echo,
        } = Self::new_group_state(provider, group, &qgid, payload)?;
        let encrypted_group_state = group_state.encrypt(&ear_key)?;

        self.store_new_group(
            [NewGroupLeg {
                group_id: reserved_group_id,
                encrypted_group_state,
                label: "group state",
            }],
            echo,
            &qgid,
            &ear_key,
            creator_client_reference,
            GroupInsert::IgnoreConflict,
        )
        .await?;

        Ok(Response::new(CreateGroupResponse {}))
    }

    async fn create_apq_group(
        &self,
        request: Request<SignedRequest<CreateApqGroupRequest>>,
    ) -> Result<Response<CreateApqGroupResponse>, Status> {
        let request = request.into_inner();

        // First use unverified payload; later we verify it using the user credential from the
        // leaf node.
        let payload = request
            .inner()
            .payload
            .as_ref()
            .ok_or_missing_field("payload")?;
        self.verify_client_version(payload.client_metadata.as_ref())?;

        let chat = NewApqChatData::from_payload(payload)?;

        // Create t group state
        let (t_qgid, t_group_state, ear_key) = self.extract_group_state(
            payload
                .t_group_data
                .as_ref()
                .ok_or_missing_field("t_group_data")?,
            &chat.encrypted_user_profile_key,
            &chat.creator_client_reference,
            &chat.room_state,
        )?;
        let t_user_credential = creator_credential(
            &t_group_state.group,
            payload.creator_user_credential.as_ref(),
        )?;

        // Now we can verify the payload
        let payload: CreateApqGroupPayload = request
            .verify(t_user_credential.verifying_key())
            .map_err(InvalidSignature)?;
        self.as_connector
            .authenticate_user_credential(&t_user_credential)
            .await
            .map_err(auth_failure)?;

        // Only after authentication, so a forged request cannot spend another
        // user's allowance.
        self.consume_creation_allowance(t_user_credential.user_id())
            .await?;

        let (pq_qgid, pq_group_state, echo) =
            self.new_pq_leg(payload, &chat, &t_qgid, &t_group_state)?;

        // Encrypt and store group state
        let t_reserved_group_id = self
            .ds
            .claim_reserved_group_id(t_qgid.group_uuid())
            .ok_or_else(|| Status::invalid_argument("unreserved group id"))?;
        let pq_reserved_group_id = self
            .ds
            .claim_reserved_group_id(pq_qgid.group_uuid())
            .ok_or_else(|| Status::invalid_argument("unreserved group id"))?;
        let encrypted_t_group_state = t_group_state.encrypt(&ear_key)?;
        let encrypted_pq_group_state = pq_group_state.encrypt(&ear_key)?;

        self.store_new_group(
            [
                NewGroupLeg {
                    group_id: t_reserved_group_id,
                    encrypted_group_state: encrypted_t_group_state,
                    label: "t group state",
                },
                NewGroupLeg {
                    group_id: pq_reserved_group_id,
                    encrypted_group_state: encrypted_pq_group_state,
                    label: "pq group state",
                },
            ],
            echo,
            &t_qgid,
            &ear_key,
            chat.creator_client_reference,
            GroupInsert::IgnoreConflict,
        )
        .await?;

        Ok(Response::new(CreateApqGroupResponse {}))
    }

    type CreateGroupV2Stream = BoxStream<'static, Result<CreateGroupV2Response, Status>>;

    async fn create_group_v2(
        &self,
        request: Request<Streaming<create_group_stream::SignedCreateGroupV2Request>>,
    ) -> Result<Response<Self::CreateGroupV2Stream>, Status> {
        let incoming = request.into_inner();
        // The stream sends at most two messages, so no send blocks
        let (outgoing_tx, outgoing_rx) = mpsc::channel(2);

        // Spawned, so that a client going away cannot cancel a creation between
        // its commit and the echo dispatch.
        let ds = self.clone();
        self.tasks.spawn(
            async move {
                create_group_stream::run_protocol(
                    &ds,
                    &ds.ds.create_group_streams,
                    &ds.ds.stop,
                    incoming,
                    outgoing_tx,
                )
                .await;
            }
            .in_current_span(),
        );

        let outgoing = ReceiverStream::new(outgoing_rx);
        Ok(Response::new(Box::pin(outgoing)))
    }

    async fn welcome_info(
        &self,
        request: Request<SignedRequest<WelcomeInfoRequest, 2>>,
    ) -> Result<Response<WelcomeInfoResponse>, Status> {
        let request = request.into_inner();

        let sender: ClientVerifyingKey = request
            .inner()
            .payload
            .as_ref()
            .ok_or_missing_field("payload")?
            .sender
            .clone()
            .ok_or_missing_field("sender")?
            .into();
        let payload: WelcomeInfoPayload = request.verify(&sender).map_err(InvalidSignature)?;
        self.verify_client_version(payload.client_metadata.as_ref())?;

        let qgid = payload.validated_qgid(&self.ds.own_domain)?;
        let ear_key = payload.ear_key()?;
        let welcome_epoch = payload.epoch.ok_or_missing_field("epoch")?.into();
        let joiner = SignaturePublicKey::from(sender);

        let encrypted_record =
            DsWelcomeInfo::load(&self.ds.db_pool, qgid.group_uuid(), welcome_epoch)
                .await
                .map_err(|error| {
                    error!(%error, "Failed to load welcome info");
                    Status::internal("Failed to load welcome info")
                })?;

        // Both the wrong key and a joiner this epoch never added look the same
        // from the outside, so the endpoint does not report whether the row is
        // there.
        let ds_welcome_info = match encrypted_record {
            Some(ciphertext) => {
                DsWelcomeInfo::decrypt(&ear_key, &ciphertext, qgid.group_uuid(), welcome_epoch)
                    .map_err(|error| {
                        warn!(%error, "Failed to decrypt welcome info");
                        NoWelcomeInfoFound
                    })?
            }
            // A Welcome issued before the move to `ds_welcome_info`. Remove with
            // the rest of the legacy path.
            None => {
                let (_, group_state) = self
                    .load_group_state_immutable(&qgid, &ear_key)
                    .await
                    .map_err(to_status)?;
                group_state
                    .legacy_welcome_info(welcome_epoch)
                    .ok_or(NoWelcomeInfoFound)?
            }
        };

        if !ds_welcome_info.is_authorized(&joiner) {
            return Err(NoWelcomeInfoFound.into());
        }
        let (ratchet_tree, profiles, room_state) =
            ds_welcome_info.into_parts().ok_or(NoWelcomeInfoFound)?;

        let ratchet_tree = ratchet_tree.try_ref_into().invalid_tls("ratchet_tree")?;

        let (encrypted_user_profile_keys, indexed_encrypted_user_profile_keys) = profiles
            .into_iter()
            .fold((Vec::new(), Vec::new()), |(mut a, mut b), (index, key)| {
                a.push(key.clone().into());
                b.push(IndexedEncryptedUserProfileKey {
                    leaf_index: index.u32(),
                    encrypted_user_profile_key: Some(key.into()),
                });
                (a, b)
            });

        Ok(Response::new(WelcomeInfoResponse {
            ratchet_tree: Some(ratchet_tree),
            encrypted_user_profile_keys,
            room_state: Some(
                room_state
                    .unverified()
                    .try_ref_into()
                    .invalid_tls("room_state")?,
            ),
            indexed_encrypted_user_profile_keys,
        }))
    }

    async fn external_commit_info(
        &self,
        request: Request<ExternalCommitInfoRequest>,
    ) -> Result<Response<ExternalCommitInfoResponse>, Status> {
        let request = request.into_inner();
        self.verify_client_version(request.client_metadata.as_ref())?;

        let qgid = request.qgid.ok_or_missing_field("qgid")?.try_ref_into()?;
        let ear_key = request
            .group_state_ear_key
            .ok_or_missing_field("group_state_ear_key")?
            .try_ref_into()?;
        let pq_qgid = request
            .pq_qgid
            .as_ref()
            .map(TryRefInto::try_ref_into)
            .transpose()?;

        let (group_state, pq_group_state) = self
            .load_group_state_immutable_pair(&qgid, |_| Ok(pq_qgid), &ear_key)
            .await
            .map_err(to_status)?;

        let commit_info = group_state.external_commit_info();
        let pq_commit_info = pq_group_state
            .as_ref()
            .map(DsGroupState::external_commit_info);

        Ok(Response::new(ExternalCommitInfoResponse {
            group_info: Some(
                commit_info
                    .group_info
                    .try_into()
                    .invalid_tls("group_info")?,
            ),
            ratchet_tree: Some(
                commit_info
                    .ratchet_tree
                    .try_ref_into()
                    .invalid_tls("ratchet_tree")?,
            ),
            encrypted_user_profile_keys: commit_info
                .encrypted_user_profile_keys
                .into_iter()
                .map(From::from)
                .collect(),
            room_state: Some(
                commit_info
                    .room_state
                    .unverified()
                    .try_ref_into()
                    .invalid_tls("room_state")?,
            ),
            proposals: commit_info.proposals.into_iter().map(From::from).collect(),
            indexed_encrypted_user_profile_keys: group_state
                .member_profiles
                .into_iter()
                .map(|(index, profile)| IndexedEncryptedUserProfileKey {
                    leaf_index: index.u32(),
                    encrypted_user_profile_key: Some(profile.encrypted_user_profile_key.into()),
                })
                .collect(),
            pq_group_info: pq_commit_info
                .as_ref()
                .map(|info| info.group_info.clone().try_into())
                .transpose()
                .invalid_tls("pq_group_info")?,
            pq_ratchet_tree: pq_commit_info
                .as_ref()
                .map(|info| info.ratchet_tree.try_ref_into())
                .transpose()
                .invalid_tls("pq_ratchet_tree")?,
            pq_proposals: pq_commit_info
                .map(|info| info.proposals.into_iter().map(From::from).collect())
                .unwrap_or_default(),
        }))
    }

    async fn epoch_snapshot(
        &self,
        request: Request<EpochSnapshotRequest>,
    ) -> Result<Response<EpochSnapshotResponse>, Status> {
        let request = request.into_inner();
        self.verify_client_version(request.client_metadata.as_ref())?;

        let qgid = request.validated_qgid(self.ds.own_domain())?;
        let ear_key: GroupStateEarKey = request
            .group_state_ear_key
            .ok_or_missing_field("group_state_ear_key")?
            .try_ref_into()?;
        let epoch = GroupEpoch::from(request.epoch);

        let ciphertext = DsEpochSnapshot::load(
            &self.ds.db_pool,
            qgid.group_uuid(),
            epoch,
            EPOCH_SNAPSHOT_EXPIRATION,
        )
        .await
        .map_err(|error| {
            error!(%error, "Failed to load epoch snapshot");
            Status::internal("Failed to load epoch snapshot")
        })?
        .ok_or(NoEpochSnapshotFound)?;

        let snapshot = DsEpochSnapshot::decrypt(&ear_key, &ciphertext, qgid.group_uuid(), epoch)
            .map_err(|error| {
                warn!(%error, "Failed to decrypt epoch snapshot");
                NoEpochSnapshotFound
            })?;

        let EpochSnapshotParts {
            group_info,
            ratchet_tree,
            room_state,
            pq,
            join_commit,
            pq_join_commit,
        } = snapshot.into_parts().ok_or(NoEpochSnapshotFound)?;

        let (pq_group_info, pq_ratchet_tree) = match pq {
            Some((pq_group_info, pq_ratchet_tree)) => (
                Some(pq_group_info.try_into().invalid_tls("pq_group_info")?),
                Some(
                    pq_ratchet_tree
                        .try_ref_into()
                        .invalid_tls("pq_ratchet_tree")?,
                ),
            ),
            None => (None, None),
        };

        Ok(Response::new(EpochSnapshotResponse {
            group_info: Some(group_info.try_into().invalid_tls("group_info")?),
            ratchet_tree: Some(ratchet_tree.try_ref_into().invalid_tls("ratchet_tree")?),
            room_state: Some(room_state.try_ref_into().invalid_tls("room_state")?),
            pq_group_info,
            pq_ratchet_tree,
            join_commit,
            pq_join_commit,
        }))
    }

    async fn connection_group_info(
        &self,
        request: Request<ConnectionGroupInfoRequest>,
    ) -> Result<Response<ConnectionGroupInfoResponse>, Status> {
        let request = request.into_inner();
        self.verify_client_version(request.client_metadata.as_ref())?;

        let qgid: QualifiedGroupId = request
            .group_id
            .ok_or_missing_field("group_id")?
            .try_ref_into()?;
        let ear_key: GroupStateEarKey = request
            .group_state_ear_key
            .ok_or_missing_field("group_state_ear_key")?
            .try_ref_into()?;

        let (group_state, pq_group_state) = self
            .load_group_state_immutable_pair(&qgid, apq_pq_qgid, &ear_key)
            .await
            .map_err(to_status)?;
        let commit_info = group_state.external_commit_info();
        let pq_commit_info = pq_group_state
            .as_ref()
            .map(DsGroupState::external_commit_info);

        let group_info = commit_info
            .group_info
            .try_into()
            .invalid_tls("group_info")?;
        let ratchet_tree = commit_info
            .ratchet_tree
            .try_ref_into()
            .invalid_tls("ratchet_tree")?;
        Ok(Response::new(ConnectionGroupInfoResponse {
            group_info: Some(group_info),
            ratchet_tree: Some(ratchet_tree),
            encrypted_user_profile_keys: commit_info
                .encrypted_user_profile_keys
                .into_iter()
                .map(From::from)
                .collect(),
            room_state: Some(
                commit_info
                    .room_state
                    .unverified()
                    .try_ref_into()
                    .invalid_tls("room_state")?,
            ),
            proposals: commit_info.proposals.into_iter().map(From::from).collect(),
            indexed_encrypted_user_profile_keys: group_state
                .member_profiles
                .into_iter()
                .map(|(index, profile)| IndexedEncryptedUserProfileKey {
                    leaf_index: index.u32(),
                    encrypted_user_profile_key: Some(profile.encrypted_user_profile_key.into()),
                })
                .collect(),
            pq_group_info: pq_commit_info
                .as_ref()
                .map(|info| info.group_info.clone().try_into())
                .transpose()
                .invalid_tls("pq_group_info")?,
            pq_ratchet_tree: pq_commit_info
                .as_ref()
                .map(|info| info.ratchet_tree.try_ref_into())
                .transpose()
                .invalid_tls("pq_ratchet_tree")?,
            pq_proposals: pq_commit_info
                .map(|info| info.proposals.into_iter().map(From::from).collect())
                .unwrap_or_default(),
        }))
    }

    async fn join_connection_group(
        &self,
        request: Request<JoinConnectionGroupRequest>,
    ) -> Result<Response<JoinConnectionGroupResponse>, Status> {
        let request = request.into_inner();
        self.verify_client_version(request.client_metadata.as_ref())?;

        let external_commit: AssistedMessageIn = request
            .external_commit
            .ok_or_missing_field("external_commit")?
            .try_ref_into()
            .invalid_tls("external_commit")?;
        let qgid = external_commit.validated_qgid(self.ds.own_domain())?;
        let ear_key = request
            .group_state_ear_key
            .ok_or_missing_field("group_state_ear_key")?
            .try_ref_into()?;
        let qs_client_reference: identifiers::QsReference = request
            .qs_client_reference
            .ok_or_missing_field("qs_client_reference")?
            .try_into()?;
        let group_bootstrap = request.group_bootstrap;

        let mut connection = self.acquire_connection().await?;
        let (timestamp, echo) = self
            .update_group_state_without_verification(
                &mut connection,
                &qgid,
                &ear_key,
                async |group_state, _group_data, _connection| {
                    if group_state.is_apq() {
                        return Err(Status::failed_precondition(
                            "Non APQ operation on an APQ group",
                        ));
                    }

                    // Destination clients do not contain self yet, TODO: will need to be adjusted with virtual clients
                    let destination_clients: Vec<_> = group_state.destination_clients().collect();

                    let outcome = group_state
                        .join_connection_group(
                            external_commit,
                            qs_client_reference.clone(),
                            ConnectionGroupJoin::Accept,
                        )?
                        .authenticate(&self.as_connector)
                        .await?;

                    group_state.proposals.clear();

                    // Dispatched by the caller once the snapshot the echo points at is committed.
                    let echo = connection_group_join_echo(
                        group_bootstrap,
                        outcome.snapshot_epoch,
                        qgid.clone().into(),
                        None,
                    )?;

                    let timestamp = self
                        .fan_out_message_without_notifications(
                            outcome.message,
                            destination_clients,
                            true,
                        )
                        .await;
                    Ok((timestamp, echo))
                },
            )
            .await?;
        // Not held during the echo
        drop(connection);

        if let Some(echo) = echo {
            self.dispatch_group_bootstrap_echo(echo, qs_client_reference)
                .await;
        }

        Ok(Response::new(JoinConnectionGroupResponse {
            fanout_timestamp: Some(timestamp.into()),
        }))
    }

    async fn apq_join_connection_group(
        &self,
        request: Request<ApqJoinConnectionGroupRequest>,
    ) -> Result<Response<ApqJoinConnectionGroupResponse>, Status> {
        let request = request.into_inner();

        self.verify_client_version(request.client_metadata.as_ref())?;

        let external_commit = request.apq_message()?;
        let ear_key: GroupStateEarKey = request
            .group_state_ear_key
            .ok_or_missing_field("group_state_ear_key")?
            .try_ref_into()?;
        let qs_client_reference: identifiers::QsReference = request
            .qs_client_reference
            .ok_or_missing_field("qs_client_reference")?
            .try_into()?;
        let group_bootstrap = request.group_bootstrap;
        let t_qgid = external_commit
            .t_message
            .validated_qgid(self.ds.own_domain())?;
        let pq_qgid = external_commit
            .pq_message
            .validated_qgid(self.ds.own_domain())?;

        let (timestamp, echo) = self
            .update_apq_group_state_without_verification(
                &ear_key,
                external_commit,
                async |t_group_state, pq_group_state, external_commit| {
                    let destination_clients: Vec<_> = t_group_state.destination_clients().collect();
                    let outcome = DsGroupState::apq_join_connection_group(
                        t_group_state,
                        pq_group_state,
                        external_commit,
                        qs_client_reference.clone(),
                        ConnectionGroupJoin::Accept,
                    )?
                    .authenticate(&self.as_connector)
                    .await?;

                    t_group_state.proposals.clear();
                    pq_group_state.proposals.clear();

                    // Dispatched by the caller once the snapshot the echo points at is committed.
                    let echo = connection_group_join_echo(
                        group_bootstrap,
                        outcome.snapshot_epoch,
                        t_qgid.into(),
                        Some(pq_qgid.into()),
                    )?;

                    let timestamp = TimeStamp::now();
                    let payload =
                        QsQueueMessagePayload::apq_mls_message(timestamp, outcome.message);
                    self.fan_out_message_without_notifications(payload, destination_clients, true)
                        .await;
                    Ok((timestamp, echo))
                },
            )
            .await?;

        if let Some(echo) = echo {
            self.dispatch_group_bootstrap_echo(echo, qs_client_reference)
                .await;
        }

        Ok(Response::new(ApqJoinConnectionGroupResponse {
            fanout_timestamp: Some(timestamp.into()),
        }))
    }

    async fn close_connection_group(
        &self,
        request: Request<CloseConnectionGroupRequest>,
    ) -> Result<Response<CloseConnectionGroupResponse>, Status> {
        let request = request.into_inner();
        self.verify_client_version(request.client_metadata.as_ref())?;

        let external_commit: AssistedMessageIn = request
            .external_commit
            .ok_or_missing_field("external_commit")?
            .try_ref_into()
            .invalid_tls("external_commit")?;
        let delete_commit: AssistedMessageIn = request
            .delete_commit
            .ok_or_missing_field("delete_commit")?
            .try_ref_into()
            .invalid_tls("delete_commit")?;
        let qgid = external_commit.validated_qgid(self.ds.own_domain())?;
        let ear_key = request
            .group_state_ear_key
            .ok_or_missing_field("group_state_ear_key")?
            .try_ref_into()?;
        let qs_client_reference: identifiers::QsReference = request
            .qs_client_reference
            .ok_or_missing_field("qs_client_reference")?
            .try_into()?;

        let mut connection = self.acquire_connection().await?;
        let timestamp = self
            .update_group_state_without_verification(
                &mut connection,
                &qgid,
                &ear_key,
                async |group_state, _group_data, _connection| {
                    if group_state.is_apq() {
                        return Err(Status::failed_precondition(
                            "Non APQ operation on an APQ group",
                        ));
                    }
                    // The members before the join, which is the sender.
                    let destination_clients: Vec<_> = group_state.destination_clients().collect();
                    let closed = group_state
                        .close_connection_group(
                            external_commit,
                            delete_commit,
                            qs_client_reference,
                        )?
                        .authenticate(&self.as_connector)
                        .await?;
                    group_state.proposals.clear();

                    self.fan_out_message_without_notifications(
                        closed.join,
                        destination_clients.clone(),
                        true,
                    )
                    .await;
                    let timestamp = self
                        .fan_out_message_without_notifications(
                            closed.delete,
                            destination_clients,
                            true,
                        )
                        .await;
                    Ok(timestamp)
                },
            )
            .await?;

        Ok(Response::new(CloseConnectionGroupResponse {
            fanout_timestamp: Some(timestamp.into()),
        }))
    }

    async fn apq_close_connection_group(
        &self,
        request: Request<ApqCloseConnectionGroupRequest>,
    ) -> Result<Response<ApqCloseConnectionGroupResponse>, Status> {
        let request = request.into_inner();
        self.verify_client_version(request.client_metadata.as_ref())?;

        let external_commit =
            apq_assisted_message(request.external_commit.as_ref(), "external_commit")?;
        let delete_commit = apq_assisted_message(request.delete_commit.as_ref(), "delete_commit")?;
        let ear_key: GroupStateEarKey = request
            .group_state_ear_key
            .ok_or_missing_field("group_state_ear_key")?
            .try_ref_into()?;
        let qs_client_reference: identifiers::QsReference = request
            .qs_client_reference
            .ok_or_missing_field("qs_client_reference")?
            .try_into()?;

        let timestamp = self
            .update_apq_group_state_without_verification(
                &ear_key,
                external_commit,
                async |t_group_state, pq_group_state, external_commit| {
                    // The members before the join, which is the sender.
                    let destination_clients: Vec<_> = t_group_state.destination_clients().collect();
                    let closed = DsGroupState::apq_close_connection_group(
                        t_group_state,
                        pq_group_state,
                        external_commit,
                        delete_commit,
                        qs_client_reference,
                    )?
                    .authenticate(&self.as_connector)
                    .await?;
                    t_group_state.proposals.clear();
                    pq_group_state.proposals.clear();

                    let join =
                        QsQueueMessagePayload::apq_mls_message(TimeStamp::now(), closed.join);
                    self.fan_out_message_without_notifications(
                        join,
                        destination_clients.clone(),
                        true,
                    )
                    .await;
                    let timestamp = TimeStamp::now();
                    let delete = QsQueueMessagePayload::apq_mls_message(timestamp, closed.delete);
                    self.fan_out_message_without_notifications(delete, destination_clients, true)
                        .await;
                    Ok(timestamp)
                },
            )
            .await?;

        Ok(Response::new(ApqCloseConnectionGroupResponse {
            fanout_timestamp: Some(timestamp.into()),
        }))
    }

    async fn resync(
        &self,
        request: Request<SignedRequest<ResyncRequest>>,
    ) -> Result<Response<ResyncResponse>, Status> {
        let request = request.into_inner();

        let payload = request
            .inner()
            .payload
            .as_ref()
            .ok_or_missing_field("payload")?;
        self.verify_client_version(payload.client_metadata.as_ref())?;

        let sender_index: LeafNodeIndex = payload.sender.ok_or_missing_field("sender")?.into();

        let timestamp = self
            .update_group_state(
                RpcMethod::Resync,
                request,
                Some(sender_index),
                async |verified_data| {
                    let LeafVerificationData::<'_, ResyncPayload, true> {
                        group_state,
                        sender_index,
                        message: external_commit,
                        ..
                    } = verified_data;

                    if group_state.is_apq() {
                        return Err(Status::failed_precondition(
                            "APQ group requires an APQ resync",
                        ));
                    }

                    let mut destination_clients: Vec<_> = group_state
                        .other_destination_clients(sender_index)
                        .collect();
                    let broadcast_to_all_client_queues =
                        group_state.broadcast_to_all_client_queues();

                    let outcome = group_state
                        .resync_client(external_commit, sender_index)?
                        .authenticate(&self.as_connector)
                        .await?;

                    // A sibling emulator client took over the virtual client's leaf;
                    // the leaf's previous occupant has to process the commit to follow
                    // onto it.
                    destination_clients.extend(outcome.sibling_queue);

                    group_state.proposals.clear();

                    let timestamp = self
                        .fan_out_message_without_notifications(
                            outcome.message,
                            destination_clients,
                            broadcast_to_all_client_queues,
                        )
                        .await;
                    Ok(timestamp)
                },
            )
            .await?;

        Ok(Response::new(ResyncResponse {
            fanout_timestamp: Some(timestamp.into()),
        }))
    }

    async fn apq_resync(
        &self,
        request: Request<SignedRequest<ApqResyncRequest>>,
    ) -> Result<Response<ApqResyncResponse>, Status> {
        let request = request.into_inner();

        let payload = request
            .inner()
            .payload
            .as_ref()
            .ok_or_missing_field("payload")?;
        self.verify_client_version(payload.client_metadata.as_ref())?;

        let sender_index: LeafNodeIndex = payload.sender.ok_or_missing_field("sender")?.into();

        let fanout_timestamp: TimeStamp = self
            .update_apq_group_state(
                RpcMethod::ApqResync,
                request,
                Some(sender_index),
                async |ApqVerificationData {
                           payload: _,
                           t_group_state,
                           pq_group_state,
                           message: external_commit,
                           t_sender_index,
                           ear_key: _,
                       }: ApqVerificationData<'_, ApqResyncPayload>| {
                    // Collect destination clients *before* the commit is accepted.
                    let mut destination_clients: Vec<_> = t_group_state
                        .other_destination_clients(t_sender_index)
                        .collect();

                    let outcome = DsGroupState::apq_resync_client(
                        t_group_state,
                        pq_group_state,
                        external_commit,
                        t_sender_index,
                    )?
                    .authenticate(&self.as_connector)
                    .await?;

                    // A sibling emulator client took over the virtual client's
                    // leaf; its previous occupant has to follow onto it.
                    destination_clients.extend(outcome.sibling_queue);

                    t_group_state.proposals.clear();
                    pq_group_state.proposals.clear();

                    let timestamp = TimeStamp::now();
                    let apq_payload =
                        QsQueueMessagePayload::apq_mls_message(timestamp, outcome.message);

                    Ok(ApqFanOut {
                        broadcast: (apq_payload, destination_clients),
                        individual: Default::default(),
                        value: timestamp,
                    })
                },
            )
            .await?;

        Ok(Response::new(ApqResyncResponse {
            fanout_timestamp: Some(fanout_timestamp.into()),
        }))
    }

    async fn self_remove(
        &self,
        request: Request<SignedRequest<SelfRemoveRequest, 2>>,
    ) -> Result<Response<SelfRemoveResponse>, Status> {
        let request = request.into_inner();

        request
            .inner()
            .signature
            .as_ref()
            .ok_or_missing_field("signature")?;

        let payload = request
            .inner()
            .payload
            .as_ref()
            .ok_or_missing_field("payload")?;
        self.verify_client_version(payload.client_metadata.as_ref())?;

        let timestamp = self
            .update_group_state(
                RpcMethod::SelfRemove,
                request,
                None,
                async |verification_data| {
                    let LeafVerificationData::<'_, SelfRemovePayload, true> {
                        group_state,
                        sender_index,
                        message: remove_proposal,
                        ..
                    } = verification_data;

                    if group_state.is_apq() {
                        return Err(Status::failed_precondition(
                            "APQ group requires an APQ self remove",
                        ));
                    }

                    let destination_clients: Vec<_> = group_state
                        .other_destination_clients(sender_index)
                        .collect();
                    let broadcast_to_all_client_queues =
                        group_state.broadcast_to_all_client_queues();

                    let group_message = group_state.self_remove_client(remove_proposal)?;

                    let timestamp = self
                        .fan_out_message_without_notifications(
                            group_message,
                            destination_clients,
                            broadcast_to_all_client_queues,
                        )
                        .await;
                    Ok(timestamp)
                },
            )
            .await?;

        Ok(Response::new(SelfRemoveResponse {
            fanout_timestamp: Some(timestamp.into()),
        }))
    }

    async fn apq_self_remove(
        &self,
        request: Request<SignedRequest<ApqSelfRemoveRequest, 1>>,
    ) -> Result<Response<ApqSelfRemoveResponse>, Status> {
        let request = request.into_inner();

        // Short circuit requests without a signature
        request
            .inner()
            .signature
            .as_ref()
            .ok_or_missing_field("signature")?;

        let payload = request
            .inner()
            .payload
            .as_ref()
            .ok_or_missing_field("payload")?;
        self.verify_client_version(payload.client_metadata.as_ref())?;

        let fanout_timestamp = self
            .update_apq_group_state(
                RpcMethod::ApqSelfRemove,
                request,
                None,
                async |ApqVerificationData {
                           payload: _,
                           t_group_state,
                           pq_group_state,
                           message:
                               ApqAssistedMessageIn {
                                   t_message,
                                   pq_message,
                               },
                           t_sender_index,
                           ear_key: _,
                       }: ApqVerificationData<'_, ApqSelfRemovePayload>| {
                    let destination_clients: Vec<_> = t_group_state
                        .other_destination_clients(t_sender_index)
                        .collect();

                    let pq_serialized =
                        pq_group_state.self_remove_client_without_room_state(pq_message)?;
                    let t_serialized = t_group_state.self_remove_client(t_message)?;

                    let timestamp = TimeStamp::now();
                    let apq_payload = QsQueueMessagePayload::apq_mls_message(
                        timestamp,
                        SerializedMlsMessage::combine_apq(t_serialized, pq_serialized),
                    );

                    Ok(ApqFanOut {
                        broadcast: (apq_payload, destination_clients),
                        individual: Default::default(),
                        value: timestamp,
                    })
                },
            )
            .await?;

        Ok(Response::new(ApqSelfRemoveResponse {
            fanout_timestamp: Some(fanout_timestamp.into()),
        }))
    }

    async fn send_message(
        &self,
        request: Request<SignedRequest<SendMessageRequest>>,
    ) -> Result<Response<SendMessageResponse>, Status> {
        let request = request.into_inner();

        request
            .inner()
            .signature
            .as_ref()
            .ok_or_missing_field("signature")?;

        let payload = request
            .inner()
            .payload
            .as_ref()
            .ok_or_missing_field("payload")?;
        self.verify_client_version(payload.client_metadata.as_ref())?;

        let sender_index = payload.sender.ok_or_missing_field("sender")?.into();

        let ear_key = request.inner().ear_key()?;
        let message = request.inner().message()?;
        let qgid = message.validated_qgid(self.ds.own_domain())?;

        // No transaction needed as we do not update the group state and
        // application messages are out-of-order tolerant.
        let mut connection = self.acquire_connection().await?;
        let (_, group_state) = self
            .load_group_state::<false>(&mut connection, &qgid, &ear_key)
            .await
            .map_err(to_status)?;
        ensure_no_tombstone(&group_state)?;

        // verify signature
        let sender_key = sender_verifying_key(&group_state, sender_index)?;
        let payload: SendMessagePayload = request.verify(&sender_key).map_err(InvalidSignature)?;
        charge_identity(
            &mut connection,
            &self.identity_limits,
            RpcMethod::SendMessage,
            Identity::DsMember(&qgid, sender_index),
        )
        .await?;

        if let Some(tags) = payload.collision_tags {
            let msg_epoch = message.epoch().as_u64();
            super::collision_tags::check_and_insert(
                &mut connection,
                qgid.group_uuid(),
                msg_epoch as i64,
                tags,
            )
            .await?;
        }
        // Not held during the fan out
        drop(connection);

        let destination_clients = group_state.other_destination_clients(sender_index);
        let broadcast_to_all_client_queues = group_state.broadcast_to_all_client_queues();

        // Messages from legacy clients won't have this field set. Default to false.
        let suppress_notifications = payload.suppress_notifications.unwrap_or(false);

        let timestamp = self
            .fan_out_message(
                message.into_serialized_mls_message(),
                destination_clients,
                suppress_notifications,
                broadcast_to_all_client_queues,
            )
            .await;

        Ok(Response::new(SendMessageResponse {
            fanout_timestamp: Some(timestamp.into()),
        }))
    }

    async fn delete_group(
        &self,
        request: Request<SignedRequest<DeleteGroupRequest>>,
    ) -> Result<Response<DeleteGroupResponse>, Status> {
        let request = request.into_inner();

        request
            .inner()
            .signature
            .as_ref()
            .ok_or_missing_field("signature")?;

        let payload = request
            .inner()
            .payload
            .as_ref()
            .ok_or_missing_field("payload")?;
        self.verify_client_version(payload.client_metadata.as_ref())?;

        let timestamp = self
            .update_group_state(
                RpcMethod::DeleteGroup,
                request,
                None,
                async |verification_data| {
                    let LeafVerificationData::<'_, DeleteGroupPayload, true> {
                        group_state,
                        sender_index,
                        message: commit,
                        ..
                    } = verification_data;

                    if group_state.is_apq() {
                        return Err(Status::failed_precondition(
                            "APQ group requires an APQ delete",
                        ));
                    }

                    let destination_clients: Vec<_> = group_state
                        .other_destination_clients(sender_index)
                        .collect();
                    let broadcast_to_all_client_queues =
                        group_state.broadcast_to_all_client_queues();

                    let group_message = group_state.delete_group(commit, DeleteKind::Member)?;

                    let timestamp = self
                        .fan_out_message_without_notifications(
                            group_message,
                            destination_clients,
                            broadcast_to_all_client_queues,
                        )
                        .await;
                    Ok(timestamp)
                },
            )
            .await?;

        Ok(Response::new(DeleteGroupResponse {
            fanout_timestamp: Some(timestamp.into()),
        }))
    }

    async fn apq_delete_group(
        &self,
        request: Request<SignedRequest<ApqDeleteGroupRequest>>,
    ) -> Result<Response<ApqDeleteGroupResponse>, Status> {
        let request = request.into_inner();

        request
            .inner()
            .signature
            .as_ref()
            .ok_or_missing_field("signature")?;

        let payload = request
            .inner()
            .payload
            .as_ref()
            .ok_or_missing_field("payload")?;
        self.verify_client_version(payload.client_metadata.as_ref())?;

        let timestamp: TimeStamp = self
            .update_apq_group_state(
                RpcMethod::ApqDeleteGroup,
                request,
                None,
                async |verification_data| {
                    let ApqVerificationData::<'_, ApqDeleteGroupPayload> {
                        payload: _,
                        t_group_state,
                        pq_group_state,
                        message: commit,
                        t_sender_index,
                        ear_key: _,
                    } = verification_data;
                    let destination_clients: Vec<_> = t_group_state
                        .other_destination_clients(t_sender_index)
                        .collect();

                    let serialized_apq_message = DsGroupState::delete_apq_group(
                        t_group_state,
                        pq_group_state,
                        commit,
                        DeleteKind::Member,
                    )?;

                    let timestamp = TimeStamp::now();
                    let apq_payload =
                        QsQueueMessagePayload::apq_mls_message(timestamp, serialized_apq_message);

                    Ok(ApqFanOut {
                        broadcast: (apq_payload, destination_clients),
                        individual: Default::default(),
                        value: timestamp,
                    })
                },
            )
            .await?;

        Ok(Response::new(ApqDeleteGroupResponse {
            fanout_timestamp: Some(timestamp.into()),
        }))
    }

    async fn group_operation(
        &self,
        request: Request<SignedRequest<GroupOperationRequest>>,
    ) -> Result<Response<GroupOperationResponse>, Status> {
        let request = request.into_inner();

        request
            .inner()
            .signature
            .as_ref()
            .ok_or_missing_field("signature")?;

        let payload = request
            .inner()
            .payload
            .as_ref()
            .ok_or_missing_field("payload")?;
        self.verify_client_version(payload.client_metadata.as_ref())?;

        let (
            destination_clients,
            fan_out_payload,
            individual_fan_out_messages,
            broadcast_to_all_client_queues,
        ) = self
            .update_group_state(
                RpcMethod::GroupOperation,
                request,
                None,
                async |verification_data| {
                    let LeafVerificationData::<'_, GroupOperationPayload, true> {
                        ear_key,
                        group_state,
                        sender_index,
                        payload,
                        message: commit,
                        ..
                    } = verification_data;

                    // If specified by the client, we update our internal mapping of leaves to MemberProfile.
                    // This is used to recover groups where the OpenMLS leaves and its representation on the DS drifted.
                    if let Some((qs_client_reference, encrypted_user_profile_key)) = payload
                        .qs_client_reference
                        .zip(payload.encrypted_user_profile_key)
                    {
                        group_state.member_profiles.insert(
                            sender_index,
                            MemberProfile {
                                leaf_index: sender_index,
                                client_queue_config: qs_client_reference.try_into()?,
                                activity_time: TimeStamp::now(),
                                activity_epoch: group_state.group().epoch(),
                                encrypted_user_profile_key: encrypted_user_profile_key
                                    .try_into()?,
                            },
                        );
                    }

                    let params = GroupOperationParams {
                        commit,
                        add_users_info_option: payload
                            .add_users_info
                            .map(|info| info.try_into())
                            .transpose()?,
                    };
                    let client_references_signature = payload
                        .client_references_signature
                        .map(TryInto::try_into)
                        .transpose()?;
                    let client_references_before = ClientReferencesSnapshot::of(group_state);

                    let destination_clients: Vec<_> = group_state
                        .other_destination_clients(sender_index)
                        .collect();
                    let broadcast_to_all_client_queues =
                        group_state.broadcast_to_all_client_queues();

                    let (group_message, mut individual_fan_out_messages, virtual_client_hint) =
                        group_state
                            .group_operation(params, ear_key, self.ds.max_devices.get())
                            .await?
                            .authenticate(&self.as_connector)
                            .await?;
                    let virtual_client_hint = client_references_before
                        .compare(group_state)
                        .commit_hint(
                            client_references_signature,
                            virtual_client_hint,
                            self.ds.own_domain(),
                        )
                        .map_err(GroupOperationError::from)?;

                    group_state.proposals.clear();

                    let fan_out_payload: DsFanOutPayload = group_message.into();

                    let commit_response = group_state.create_commit_response(
                        sender_index,
                        fan_out_payload.timestamp(),
                        virtual_client_hint,
                    )?;
                    individual_fan_out_messages.push(commit_response);

                    Ok((
                        destination_clients,
                        fan_out_payload,
                        individual_fan_out_messages,
                        broadcast_to_all_client_queues,
                    ))
                },
            )
            .await?;

        // Fan out the commit message to existing members
        let timestamp = self
            .fan_out_message_without_notifications(
                fan_out_payload,
                destination_clients,
                broadcast_to_all_client_queues,
            )
            .await;

        // Dispatch individual fan out messages to new members
        // TODO: Should we fan out the individual fan out messages concurrently?
        for message in individual_fan_out_messages {
            if let Err(e) = self
                .qs_connector
                .dispatch(message)
                .await
                .map_err(DistributeMessageError::Connector)
            {
                error!(%e, "Failed to dispatch message");
            };
        }

        Ok(Response::new(GroupOperationResponse {
            fanout_timestamp: Some(timestamp.into()),
        }))
    }

    async fn apq_group_operation(
        &self,
        request: Request<SignedRequest<ApqGroupOperationRequest>>,
    ) -> Result<Response<ApqGroupOperationResponse>, Status> {
        let request = request.into_inner();

        // Short circuit requests without a signature
        request
            .inner()
            .signature
            .as_ref()
            .ok_or_missing_field("signature")?;

        let payload = request
            .inner()
            .payload
            .as_ref()
            .ok_or_missing_field("payload")?;
        self.verify_client_version(payload.client_metadata.as_ref())?;

        let fanout_timestamp = self
            .update_apq_group_state(
                RpcMethod::ApqGroupOperation,
                request,
                None,
                async |ApqVerificationData {
                           payload,
                           t_group_state,
                           pq_group_state,
                           message: commit,
                           t_sender_index,
                           ear_key,
                       }: ApqVerificationData<ApqGroupOperationPayload>| {
                    // If specified by the client, we update our internal mapping of leaves to
                    // MemberProfile. This is used to recover groups where the OpenMLS leaves and
                    // its representation on the DS drifted.
                    if let Some((qs_client_reference, encrypted_user_profile_key)) = payload
                        .qs_client_reference
                        .zip(payload.encrypted_user_profile_key)
                    {
                        t_group_state.member_profiles.insert(
                            t_sender_index,
                            MemberProfile {
                                leaf_index: t_sender_index,
                                client_queue_config: qs_client_reference.try_into()?,
                                activity_time: TimeStamp::now(),
                                activity_epoch: t_group_state.group().epoch(),
                                encrypted_user_profile_key: encrypted_user_profile_key
                                    .try_into()?,
                            },
                        );
                    }

                    // Process group operation
                    let add_users_info: Option<client_ds::ApqAddUsersInfo> = payload
                        .add_users_info
                        .map(|info| info.try_into())
                        .transpose()?;
                    let client_references_signature = payload
                        .client_references_signature
                        .map(TryInto::try_into)
                        .transpose()?;
                    let client_references_before = ClientReferencesSnapshot::of(t_group_state);
                    let (t_add_users_info, pq_add_users_info) =
                        add_users_info.map(|info| info.split()).unzip();

                    // Make sure you collect destination clients before processing the commit so that new invitees (added by
                    // this commit) don't receive the commit message before their welcome bundle.
                    let destination_clients: Vec<_> = t_group_state
                        .other_destination_clients(t_sender_index)
                        .collect();

                    let ProcessedApqGroupOperation {
                        serialized_message,
                        t_add_users_state,
                        pq_welcome,
                        virtual_client_hint,
                    } = DsGroupState::process_apq_group_operation(
                        t_group_state,
                        pq_group_state,
                        commit,
                        t_add_users_info,
                        pq_add_users_info,
                        self.ds.max_devices.get(),
                    )?
                    .authenticate(&self.as_connector)
                    .await?;
                    let virtual_client_hint = client_references_before
                        .compare(t_group_state)
                        .commit_hint(
                            client_references_signature,
                            virtual_client_hint,
                            self.ds.own_domain(),
                        )
                        .map_err(GroupOperationError::from)?;

                    // Fan out the commit message to the destination clients
                    let timestamp = TimeStamp::now();

                    let apq_payload =
                        QsQueueMessagePayload::apq_mls_message(timestamp, serialized_message);

                    // Generate welcome bundles for new members
                    let mut individual_fan_out_messages = match (t_add_users_state, pq_welcome) {
                        (
                            Some(AddUsersState {
                                added_users,
                                welcome: t_welcome,
                            }),
                            Some(pq_welcome),
                        ) => t_group_state.generate_apq_fan_out_messages(
                            added_users,
                            &t_welcome,
                            &pq_welcome,
                            ear_key,
                        )?,
                        (None, None) => Vec::new(),
                        _ => {
                            warn!("T and PQ group operations inconsistently add users");
                            return Err(Status::invalid_argument(
                                "Inconsistent APQ add users info",
                            ));
                        }
                    };

                    t_group_state.proposals.clear();
                    pq_group_state.proposals.clear();

                    let commit_response = t_group_state.create_commit_response(
                        t_sender_index,
                        timestamp,
                        virtual_client_hint,
                    )?;
                    individual_fan_out_messages.push(commit_response);

                    Ok(ApqFanOut {
                        broadcast: (apq_payload, destination_clients),
                        individual: individual_fan_out_messages,
                        value: timestamp,
                    })
                },
            )
            .await?;

        Ok(Response::new(ApqGroupOperationResponse {
            fanout_timestamp: Some(fanout_timestamp.into()),
        }))
    }

    async fn update_profile_key(
        &self,
        request: Request<SignedRequest<UpdateProfileKeyRequest, 2>>,
    ) -> Result<Response<UpdateProfileKeyResponse>, Status> {
        let request = request.into_inner();

        request
            .inner()
            .signature
            .as_ref()
            .ok_or_missing_field("signature")?;

        let payload = request
            .inner()
            .payload
            .as_ref()
            .ok_or_missing_field("payload")?;
        self.verify_client_version(payload.client_metadata.as_ref())?;

        let ear_key = request.inner().ear_key()?;
        let qgid = payload.validated_qgid(self.ds.own_domain())?;
        let sender_index = payload.sender.ok_or_missing_field("sender")?.into();

        let mut connection = self.acquire_connection().await?;
        let mut charged = None;
        let result = self
            .update_group_state_without_verification(
                &mut connection,
                &qgid,
                &ear_key,
                async |group_state, _group_data, connection| {
                    // verify signature
                    let sender_key = sender_verifying_key(group_state, sender_index)?;
                    let payload: UpdateProfileKeyPayload =
                        request.verify(&sender_key).map_err(InvalidSignature)?;
                    charge_identity_in_transaction(
                        &mut *connection,
                        &self.identity_limits,
                        RpcMethod::UpdateProfileKey,
                        Identity::DsMember(&qgid, sender_index),
                    )
                    .await?;
                    charged = Some((qgid.clone(), sender_index));

                    let user_profile_key = payload
                        .encrypted_user_profile_key
                        .ok_or_missing_field("user_profile_key")?
                        .try_into()?;
                    let params = UserProfileKeyUpdateParams {
                        group_id: qgid.clone().into(),
                        sender_index,
                        user_profile_key,
                    };

                    let fan_out_payload = QsQueueMessagePayload::try_from(&params)
                        .tls_failed("QsQueueMessagePayload")?;

                    group_state.update_user_profile_key(sender_index, params.user_profile_key)?;

                    let destination_clients: Vec<_> = group_state
                        .other_destination_clients(sender_index)
                        .collect();
                    let broadcast_to_all_client_queues =
                        group_state.broadcast_to_all_client_queues();

                    self.fan_out_message_without_notifications(
                        fan_out_payload,
                        destination_clients,
                        broadcast_to_all_client_queues,
                    )
                    .await;
                    Ok(())
                },
            )
            .await;
        if result.is_err() {
            self.recharge_member(&mut connection, RpcMethod::UpdateProfileKey, charged)
                .await;
        }
        result?;

        Ok(Response::new(UpdateProfileKeyResponse {}))
    }

    async fn provision_attachment(
        &self,
        request: Request<SignedRequest<ProvisionAttachmentRequest>>,
    ) -> Result<Response<ProvisionAttachmentResponse>, Status> {
        let request = request.into_inner();

        request
            .inner()
            .signature
            .as_ref()
            .ok_or_missing_field("signature")?;

        let payload = request
            .inner()
            .payload
            .as_ref()
            .ok_or_missing_field("payload")?;
        self.verify_client_version(payload.client_metadata.as_ref())?;

        // The payload can be signed in different ways depending on the object type. The signer
        // pays for the upload.
        let (payload, payer): (ProvisionAttachmentPayload, _) = match payload.object_type() {
            StorageObjectType::Unspecified
            | StorageObjectType::Attachment
            | StorageObjectType::GroupProfile
            | StorageObjectType::UserProfile => {
                let ear_key = payload.ear_key()?;
                let qgid = payload.validated_qgid(self.ds.own_domain())?;
                let sender_index = payload.sender.ok_or_missing_field("sender")?.into();

                let mut connection = self.acquire_connection().await?;
                let (_group_data, group_state) = self
                    .load_group_state::<false>(&mut connection, &qgid, &ear_key)
                    .await
                    .map_err(to_status)?;
                ensure_no_tombstone(&group_state)?;

                let (sender_key, payer) = sender_identity(&group_state, sender_index)?;

                let payload = request.verify(&sender_key).map_err(InvalidSignature)?;
                charge_identity(
                    &mut connection,
                    &self.identity_limits,
                    RpcMethod::ProvisionAttachment,
                    Identity::DsMember(&qgid, sender_index),
                )
                .await?;
                (payload, payer)
            }
            StorageObjectType::DebugLogs => {
                let user_id: UserId = payload
                    .user_id
                    .clone()
                    .ok_or_missing_field("user_id")?
                    .try_into()?;
                let client_verifying_key = self
                    .load_client_verifying_key(&user_id)
                    .await?
                    .ok_or_else(|| auth_failure(Status::not_found("user not found")))?;

                let payload = request
                    .verify(&client_verifying_key)
                    .map_err(|error| auth_failure(InvalidSignature(error).into()))?;
                let mut connection = self.acquire_connection().await?;
                charge_identity(
                    &mut connection,
                    &self.identity_limits,
                    RpcMethod::ProvisionAttachment,
                    Identity::DsUser(&user_id),
                )
                .await?;
                (payload, Some(user_id))
            }
        };

        let content_length = payload
            .content_length
            .try_into()
            .map_err(|_| Status::invalid_argument("invalid content length"))?;

        let object_id: Option<uuid::Uuid> = payload.object_id.map(Into::into);
        if object_id.is_some_and(|id| id.is_nil()) {
            return Err(Status::invalid_argument("invalid object id"));
        }

        let response = self
            .ds
            .provision_object(
                object_id,
                payload.object_type.try_into().unwrap_or_default(),
                content_length,
                payer.as_ref(),
            )
            .await?;

        Ok(Response::new(response))
    }

    async fn get_attachment_url(
        &self,
        request: Request<SignedRequest<GetAttachmentUrlRequest>>,
    ) -> Result<Response<GetAttachmentUrlResponse>, Status> {
        let request = request.into_inner();

        request
            .inner()
            .signature
            .as_ref()
            .ok_or_missing_field("signature")?;

        let payload = request
            .inner()
            .payload
            .as_ref()
            .ok_or_missing_field("payload")?;
        self.verify_client_version(payload.client_metadata.as_ref())?;

        // the payload can be signed in different ways depending of the object type
        let payload: GetAttachmentUrlPayload = match payload.object_type() {
            StorageObjectType::Unspecified
            | StorageObjectType::Attachment
            | StorageObjectType::GroupProfile
            | StorageObjectType::UserProfile => {
                let ear_key = payload.ear_key()?;
                let qgid = payload.validated_qgid(self.ds.own_domain())?;
                let sender_index = payload.sender.ok_or_missing_field("sender")?.into();

                let mut connection = self.acquire_connection().await?;
                let (_group_data, group_state) = self
                    .load_group_state::<false>(&mut connection, &qgid, &ear_key)
                    .await
                    .map_err(to_status)?;

                let sender_key = sender_verifying_key(&group_state, sender_index)?;

                let payload = request.verify(&sender_key).map_err(InvalidSignature)?;
                charge_identity(
                    &mut connection,
                    &self.identity_limits,
                    RpcMethod::GetAttachmentUrl,
                    Identity::DsMember(&qgid, sender_index),
                )
                .await?;
                payload
            }
            StorageObjectType::DebugLogs => {
                let user_id = payload
                    .user_id
                    .clone()
                    .ok_or_missing_field("user_id")?
                    .try_into()?;
                let client_verifying_key = self
                    .load_client_verifying_key(&user_id)
                    .await?
                    .ok_or_else(|| auth_failure(Status::not_found("user not found")))?;

                let payload = request
                    .verify(&client_verifying_key)
                    .map_err(|error| auth_failure(InvalidSignature(error).into()))?;
                let mut connection = self.acquire_connection().await?;
                charge_identity(
                    &mut connection,
                    &self.identity_limits,
                    RpcMethod::GetAttachmentUrl,
                    Identity::DsUser(&user_id),
                )
                .await?;
                payload
            }
        };

        let object_id = payload.object_id.ok_or_missing_field("object_id")?.into();
        let object_type = StorageObjectType::try_from(payload.object_type).unwrap_or_default();

        Ok(self.ds.get_object_url(object_id, object_type).await?)
    }

    async fn targeted_message(
        &self,
        request: Request<SignedRequest<TargetedMessageRequest>>,
    ) -> Result<Response<TargetedMessageResponse>, Status> {
        let request = request.into_inner();

        request
            .inner()
            .signature
            .as_ref()
            .ok_or_missing_field("signature")?;

        let payload = request
            .inner()
            .payload
            .as_ref()
            .ok_or_missing_field("payload")?;

        self.verify_client_version(payload.client_metadata.as_ref())?;

        let sender_index: LeafNodeIndex = payload.sender.ok_or_missing_field("sender")?.into();

        let ear_key = request.inner().ear_key()?;
        let message = request.inner().message()?;
        let TargetedMessageType::ApplicationMessage(req) = payload
            .targeted_message_type
            .as_ref()
            .ok_or_missing_field("message type")?;
        let recipient_index = req.recipient.ok_or_missing_field("recipient")?.into();
        let qgid = message.validated_qgid(self.ds.own_domain())?;

        // No transaction needed as we do not update the group state and
        // application messages are out-of-order tolerant.
        let mut connection = self.acquire_connection().await?;
        let (_, group_state) = self
            .load_group_state::<false>(&mut connection, &qgid, &ear_key)
            .await
            .map_err(to_status)?;
        ensure_no_tombstone(&group_state)?;

        // verify signature
        let sender_key = sender_verifying_key(&group_state, sender_index)?;
        let payload: TargetedMessagePayload =
            request.verify(&sender_key).map_err(InvalidSignature)?;
        charge_identity(
            &mut connection,
            &self.identity_limits,
            RpcMethod::TargetedMessage,
            Identity::DsMember(&qgid, sender_index),
        )
        .await?;

        if let Some(tags) = payload.collision_tags {
            let msg_epoch = message.epoch().as_u64();
            super::collision_tags::check_and_insert(
                &mut connection,
                qgid.group_uuid(),
                msg_epoch as i64,
                tags,
            )
            .await?;
        }
        // Not held during the dispatch
        drop(connection);

        let destination_client = group_state
            .qs_client_ref_by_index(recipient_index)
            .ok_or_else(|| Status::invalid_argument("unknown recipient"))?;
        let broadcast_to_all_client_queues = group_state.broadcast_to_all_client_queues();

        // Messages from legacy clients won't have this field set. Default to false.
        let suppress_notifications = false;

        let fan_out_message = DsFanOutMessage {
            payload: QsQueueMessagePayload::targeted_message(message.into_serialized_mls_message())
                .map_err(|_| Status::internal("couldn't serialize targeted message"))?
                .into(),
            client_reference: destination_client,
            suppress_notifications: suppress_notifications.into(),
            broadcast_to_all_client_queues: broadcast_to_all_client_queues.into(),
            virtual_client_hint: None,
        };

        let timestamp = fan_out_message.payload.timestamp();

        self.qs_connector
            .dispatch(fan_out_message)
            .await
            .map_err(DistributeMessageError::Connector)?;

        Ok(Response::new(TargetedMessageResponse {
            fanout_timestamp: Some(timestamp.into()),
        }))
    }
}

#[derive(Debug, Error)]
enum DistributeMessageError<E> {
    #[error(transparent)]
    Join(JoinError),
    #[error(transparent)]
    Connector(E),
}

impl<E: std::error::Error> From<DistributeMessageError<E>> for Status {
    fn from(error: DistributeMessageError<E>) -> Self {
        error!(%error, "Failed to distribute message");
        Status::internal("failed to distribute message")
    }
}

struct GroupNotFoundError;

impl From<GroupNotFoundError> for Status {
    fn from(_: GroupNotFoundError) -> Self {
        Status::not_found("group not found")
    }
}

pub(super) struct InvalidSignature(pub(super) SignatureVerificationError);

impl From<InvalidSignature> for Status {
    fn from(e: InvalidSignature) -> Self {
        error!(error =% e.0, "invalid signature");
        Status::unauthenticated("invalid signature")
    }
}

/// Protobuf containing a qualified group id
pub(super) trait WithQualifiedGroupId {
    fn qgid(&self) -> Result<QualifiedGroupId, Status>;

    fn validated_qgid(&self, own_domain: &Fqdn) -> Result<QualifiedGroupId, Status> {
        let qgid = self.qgid()?;
        if qgid.owning_domain() == own_domain {
            Ok(qgid)
        } else {
            Err(NonMatchingOwnDomain(qgid).into())
        }
    }
}

struct NonMatchingOwnDomain(QualifiedGroupId);

impl From<NonMatchingOwnDomain> for Status {
    fn from(e: NonMatchingOwnDomain) -> Self {
        error!(qgid =% e.0, "group id domain does not match own domain");
        Status::invalid_argument("group id domain does not match own domain")
    }
}

impl WithQualifiedGroupId for AssistedMessageIn {
    fn qgid(&self) -> Result<QualifiedGroupId, Status> {
        self.group_id()
            .try_into()
            .invalid_tls("group_id")
            .map_err(From::from)
    }
}

impl WithQualifiedGroupId for CreateGroupPayload {
    fn qgid(&self) -> Result<QualifiedGroupId, Status> {
        self.qgid
            .as_ref()
            .ok_or_missing_field("qgid")?
            .try_ref_into()
            .map_err(From::from)
    }
}

impl WithQualifiedGroupId for WelcomeInfoPayload {
    fn qgid(&self) -> Result<QualifiedGroupId, Status> {
        self.qgid
            .as_ref()
            .ok_or_missing_field("qgid")?
            .try_ref_into()
            .map_err(From::from)
    }
}

impl WithQualifiedGroupId for EpochSnapshotRequest {
    fn qgid(&self) -> Result<QualifiedGroupId, Status> {
        self.qgid
            .as_ref()
            .ok_or_missing_field("qgid")?
            .try_ref_into()
            .map_err(From::from)
    }
}

impl WithQualifiedGroupId for UpdateProfileKeyPayload {
    fn qgid(&self) -> Result<QualifiedGroupId, Status> {
        self.group_id
            .as_ref()
            .ok_or_missing_field("group_id")?
            .try_ref_into()
            .map_err(From::from)
    }
}

impl WithQualifiedGroupId for ProvisionAttachmentPayload {
    fn qgid(&self) -> Result<QualifiedGroupId, Status> {
        self.group_id
            .as_ref()
            .ok_or_missing_field("group_id")?
            .try_ref_into()
            .map_err(From::from)
    }
}

impl WithQualifiedGroupId for GetAttachmentUrlPayload {
    fn qgid(&self) -> Result<QualifiedGroupId, Status> {
        self.group_id
            .as_ref()
            .ok_or_missing_field("group_id")?
            .try_ref_into()
            .map_err(From::from)
    }
}

impl WithQualifiedGroupId for GroupSessionData {
    fn qgid(&self) -> Result<QualifiedGroupId, Status> {
        self.qgid
            .as_ref()
            .ok_or_missing_field("qgid")?
            .try_ref_into()
            .map_err(From::from)
    }
}

/// Protobuf containing a group state ear key
pub(super) trait WithGroupStateEarKey {
    fn ear_key_proto(&self) -> Option<&v1::GroupStateEarKey>;

    fn ear_key(&self) -> Result<GroupStateEarKey, Status> {
        self.ear_key_proto()
            .ok_or_missing_field("group_state_ear_key")?
            .try_ref_into()
            .map_err(From::from)
    }
}

impl WithGroupStateEarKey for SendMessageRequest {
    fn ear_key_proto(&self) -> Option<&v1::GroupStateEarKey> {
        self.payload.as_ref()?.group_state_ear_key.as_ref()
    }
}

impl WithGroupStateEarKey for CreateGroupPayload {
    fn ear_key_proto(&self) -> Option<&v1::GroupStateEarKey> {
        self.group_state_ear_key.as_ref()
    }
}

impl WithGroupStateEarKey for DeleteGroupRequest {
    fn ear_key_proto(&self) -> Option<&v1::GroupStateEarKey> {
        self.payload.as_ref()?.group_state_ear_key.as_ref()
    }
}

impl WithGroupStateEarKey for ApqDeleteGroupRequest {
    fn ear_key_proto(&self) -> Option<&v1::GroupStateEarKey> {
        self.payload.as_ref()?.group_state_ear_key.as_ref()
    }
}

impl WithGroupStateEarKey for GroupOperationRequest {
    fn ear_key_proto(&self) -> Option<&v1::GroupStateEarKey> {
        self.payload.as_ref()?.group_state_ear_key.as_ref()
    }
}

impl WithGroupStateEarKey for TargetedMessageRequest {
    fn ear_key_proto(&self) -> Option<&v1::GroupStateEarKey> {
        self.payload.as_ref()?.group_state_ear_key.as_ref()
    }
}

impl WithGroupStateEarKey for SelfRemoveRequest {
    fn ear_key_proto(&self) -> Option<&v1::GroupStateEarKey> {
        self.payload.as_ref()?.group_state_ear_key.as_ref()
    }
}

impl WithGroupStateEarKey for ApqSelfRemoveRequest {
    fn ear_key_proto(&self) -> Option<&v1::GroupStateEarKey> {
        self.payload.as_ref()?.group_state_ear_key.as_ref()
    }
}

impl WithGroupStateEarKey for WelcomeInfoPayload {
    fn ear_key_proto(&self) -> Option<&v1::GroupStateEarKey> {
        self.group_state_ear_key.as_ref()
    }
}

impl WithGroupStateEarKey for ResyncRequest {
    fn ear_key_proto(&self) -> Option<&v1::GroupStateEarKey> {
        self.payload.as_ref()?.group_state_ear_key.as_ref()
    }
}

impl WithGroupStateEarKey for ApqResyncRequest {
    fn ear_key_proto(&self) -> Option<&v1::GroupStateEarKey> {
        self.payload.as_ref()?.group_state_ear_key.as_ref()
    }
}

impl WithGroupStateEarKey for UpdateProfileKeyRequest {
    fn ear_key_proto(&self) -> Option<&v1::GroupStateEarKey> {
        self.payload.as_ref()?.group_state_ear_key.as_ref()
    }
}

impl WithGroupStateEarKey for ProvisionAttachmentPayload {
    fn ear_key_proto(&self) -> Option<&v1::GroupStateEarKey> {
        self.group_state_ear_key.as_ref()
    }
}

impl WithGroupStateEarKey for GetAttachmentUrlPayload {
    fn ear_key_proto(&self) -> Option<&v1::GroupStateEarKey> {
        self.group_state_ear_key.as_ref()
    }
}

impl WithGroupStateEarKey for GroupSessionData {
    fn ear_key_proto(&self) -> Option<&v1::GroupStateEarKey> {
        self.group_state_ear_key.as_ref()
    }
}

impl WithGroupStateEarKey for ApqGroupOperationRequest {
    fn ear_key_proto(&self) -> Option<&v1::GroupStateEarKey> {
        self.payload.as_ref()?.group_state_ear_key.as_ref()
    }
}

/// Request containing an MLS message
trait WithMessage {
    fn message(&self) -> Result<AssistedMessageIn, Status>;
}

impl WithMessage for SendMessageRequest {
    fn message(&self) -> Result<AssistedMessageIn, Status> {
        let payload = self.payload.as_ref().ok_or_missing_field("payload")?;
        let message = payload.message.as_ref().ok_or_missing_field("message")?;
        let message = message.try_ref_into().invalid_tls("message")?;
        Ok(message)
    }
}

impl WithMessage for GroupOperationRequest {
    fn message(&self) -> Result<AssistedMessageIn, Status> {
        let payload = self.payload.as_ref().ok_or_missing_field("payload")?;
        let commit = payload.commit.as_ref().ok_or_missing_field("commit")?;
        let commit = commit.try_ref_into().invalid_tls("commit")?;
        Ok(commit)
    }
}

impl WithMessage for TargetedMessageRequest {
    fn message(&self) -> Result<AssistedMessageIn, Status> {
        let payload = self.payload.as_ref().ok_or_missing_field("payload")?;
        let TargetedMessageType::ApplicationMessage(req) = payload
            .targeted_message_type
            .as_ref()
            .ok_or_missing_field("message_type")?;
        let message = req.message.as_ref().ok_or_missing_field("request")?;
        let message = message.try_ref_into().invalid_tls("message")?;
        Ok(message)
    }
}

impl WithMessage for DeleteGroupRequest {
    fn message(&self) -> Result<AssistedMessageIn, Status> {
        let payload = self.payload.as_ref().ok_or_missing_field("payload")?;
        let commit = payload.commit.as_ref().ok_or_missing_field("commit")?;
        let commit = commit.try_ref_into().invalid_tls("commit")?;
        Ok(commit)
    }
}

impl WithMessage for SelfRemoveRequest {
    fn message(&self) -> Result<AssistedMessageIn, Status> {
        let payload = self.payload.as_ref().ok_or_missing_field("payload")?;
        let remove_proposal = payload
            .remove_proposal
            .as_ref()
            .ok_or_missing_field("remove_proposal")?;
        let remove_proposal = remove_proposal
            .try_ref_into()
            .invalid_tls("remove_proposal")?;
        Ok(remove_proposal)
    }
}

impl WithMessage for ResyncRequest {
    fn message(&self) -> Result<AssistedMessageIn, Status> {
        let payload = self.payload.as_ref().ok_or_missing_field("payload")?;
        let external_commit = payload
            .external_commit
            .as_ref()
            .ok_or_missing_field("external_commit")?;
        let message = external_commit
            .try_ref_into()
            .invalid_tls("external_commit")?;
        Ok(message)
    }
}

/// Request containing an APQ MLS message
trait WithApqMessage {
    /// Returns the T and PQ message of the request.
    fn apq_message(&self) -> Result<ApqAssistedMessageIn, Status>;
}

impl WithApqMessage for ApqSelfRemoveRequest {
    fn apq_message(&self) -> Result<ApqAssistedMessageIn, Status> {
        let payload = self.payload.as_ref().ok_or_missing_field("payload")?;
        apq_assisted_message(payload.remove_proposal.as_ref(), "remove_proposal")
    }
}

impl WithApqMessage for ApqGroupOperationRequest {
    fn apq_message(&self) -> Result<ApqAssistedMessageIn, Status> {
        let payload = self.payload.as_ref().ok_or_missing_field("payload")?;
        apq_assisted_message(payload.commit.as_ref(), "commit")
    }
}

impl WithApqMessage for ApqDeleteGroupRequest {
    fn apq_message(&self) -> Result<ApqAssistedMessageIn, Status> {
        let payload = self.payload.as_ref().ok_or_missing_field("payload")?;
        apq_assisted_message(payload.commit.as_ref(), "commit")
    }
}

impl WithApqMessage for ApqResyncRequest {
    fn apq_message(&self) -> Result<ApqAssistedMessageIn, Status> {
        let payload = self.payload.as_ref().ok_or_missing_field("payload")?;
        apq_assisted_message(payload.external_commit.as_ref(), "external_commit")
    }
}

impl WithApqMessage for ApqJoinConnectionGroupRequest {
    fn apq_message(&self) -> Result<ApqAssistedMessageIn, Status> {
        apq_assisted_message(self.external_commit.as_ref(), "external_commit")
    }
}

/// The T and PQ message of the APQ message `field`.
fn apq_assisted_message(
    message: Option<&ApqAssistedMlsMessage>,
    field: &'static str,
) -> Result<ApqAssistedMessageIn, Status> {
    let message = message.ok_or_missing_field(field)?;
    let t_message = message
        .t_message
        .as_ref()
        .ok_or_missing_field("t_message")?;
    let pq_message = message
        .pq_message
        .as_ref()
        .ok_or_missing_field("pq_message")?;
    Ok(ApqAssistedMessageIn {
        t_message: t_message.try_ref_into().invalid_tls("t_message")?,
        pq_message: pq_message.try_ref_into().invalid_tls("pq_message")?,
    })
}

struct NoWelcomeInfoFound;

impl From<NoWelcomeInfoFound> for Status {
    fn from(_: NoWelcomeInfoFound) -> Self {
        Status::not_found("no welcome info found")
    }
}

struct NoEpochSnapshotFound;

impl From<NoEpochSnapshotFound> for Status {
    fn from(_: NoEpochSnapshotFound) -> Self {
        Status::not_found("no epoch snapshot found")
    }
}

#[cfg(test)]
mod test {
    use aircommon::messages::client_ds::QsQueueMessageType;
    use tls_codec::DeserializeBytes;
    use tonic::Code;

    use super::*;

    #[test]
    fn a_virtual_client_join_with_a_group_bootstrap_echoes() {
        let group_id = GroupId::from_slice(b"t group");
        let pq_group_id = GroupId::from_slice(b"pq group");
        let echo = connection_group_join_echo(
            Some(vec![7; 4]),
            Some(GroupEpoch::from(3)),
            group_id.clone(),
            Some(pq_group_id.clone()),
        )
        .unwrap()
        .unwrap();

        assert_eq!(echo.message_type, QsQueueMessageType::GroupJoinEcho);
        let echo = GroupBootstrapEcho::tls_deserialize_exact_bytes(&echo.payload).unwrap();
        assert_eq!(echo.group_id, group_id);
        assert_eq!(echo.pq_group_id, Some(pq_group_id));
        assert_eq!(echo.epoch, GroupEpoch::from(3));
        assert_eq!(echo.group_bootstrap, vec![7; 4]);
    }

    #[test]
    fn a_plain_join_without_a_group_bootstrap_does_not_echo() {
        let echo =
            connection_group_join_echo(None, None, GroupId::from_slice(b"group"), None).unwrap();
        assert!(echo.is_none());
    }

    #[test]
    fn a_mismatch_of_group_bootstrap_and_virtual_client_joiner_is_rejected() {
        for (group_bootstrap, snapshot_epoch) in
            [(Some(vec![7; 4]), None), (None, Some(GroupEpoch::from(3)))]
        {
            let status = connection_group_join_echo(
                group_bootstrap,
                snapshot_epoch,
                GroupId::from_slice(b"group"),
                None,
            )
            .unwrap_err();
            assert_eq!(status.code(), Code::InvalidArgument);
        }
    }
}
