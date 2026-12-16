// SPDX-FileCopyrightText: 2023 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

//! This module contains the APIs of the queuing service (QS). It only performs
//! a limited amount of rate-limiting, so it should only be deployed behind a
//! rate-limiting module.
//!
//! NOTE: This document and the API stubs in this module represent a work in
//! progress and will likely change in their details. However, barring the
//! discovery of a major flaw in the current design, the general design of the
//! QS should remain the same.
//!
//! # Overview
//!
//! The QS maintains the queues of clients of the homeserver and provides the
//! following functionalities:
//!
//! * queue creation by clients (although each client can only create a single
//!   queue)
//! * enqueuing of messages by delivery services (either local or remote) that
//!   are authorized to enqueue in a given queue
//! * dequeuing of messages by the owner of a given queue
//! * updating of queue information by the owner of a given queue
//! * notification of the queue owner upon message enqueuing, either via a
//!   Websocket or via a push token
//! * queue deletion either by the queue owner or by another authorized client
//!
//! # Encryption-at-rest
//!
//! To protect the metadata visible in MLS PublicMessages, the QS encrypts
//! messages in queues to the owning client. This is done using a simple
//! construction, where the owning client provides an HPKE public key to which
//! the QS can encrypt the symmetric key it uses to encrypt messages. This key
//! is occasionally updated by sampling a fresh key and using an HKDF to combine
//! it with the existing key. The fresh key is then encrypted to the HPKE key
//! and enqueued. Additionally, with each encryption, the key is ratcheted
//! forward using the same HKDF (but without fresh key material).
//!
//! # Queue creation
//!
//! Clients can create queues that are not associated with them and are
//! therefore pseudonymous.
//!
//! # Message enqueuing
//!
//! Delivery services that want to enqueue a message in a queue with a given
//! QueueID have to prove that they are authorized by the owner of the queue by
//! providing a signature over the enqueuing request.
//!
//! The QS then encrypts the messages (see above on how messages are encrypted
//! at rest), marks them with a sequence number and enqueues them.
//!
//! # Message dequeuing
//!
//! Clients that want to dequeue messages first have to authenticate themselves
//! as the owner of the given queue.
//!
//! They can then request messages with a given range of sequence numbers. When
//! receiving such a request, the QS deletes any messages with sequence numbers
//! smaller than the smallest requested one and responds with the requested
//! messages.

use aircommon::{
    crypto::signatures::keys::QsUserVerifyingKey,
    identifiers::{Fqdn, QsClientId, QsUserId},
    messages::{QueueMessage, client_ds::DsEventMessage, push_token::PushToken},
};
use client_id_decryption_key::StorableClientIdDecryptionKey;

use displaydoc::Display;
use metrics::describe_gauge;
use sqlx::PgPool;
use tokio_util::sync::CancellationToken;

use crate::{
    air_service::{BackendService, MaxDevices, ServiceCreationError},
    errors::StorageError,
    messages::intra_backend::DsFanOutMessage,
    pseudonym::Pseudonymizer,
    qs::{queue::Queues, user_record::UserRecord},
    version::VersionPolicy,
};

mod auth;
pub mod client_api;
mod client_id_decryption_key;
mod client_reconciliation;
mod client_record;
pub mod ds_api;
pub mod errors;
mod friendship_token_keys;
pub mod grpc;
pub(crate) mod key_package;
mod key_package_backfill;
pub mod network_provider;
pub mod qs_api;
mod queue;
pub(crate) mod staged_key_package;
mod user_record;

#[derive(Debug, Clone)]
pub struct Qs {
    domain: Fqdn,
    db_pool: PgPool,
    queues: Queues,
    version_policy: VersionPolicy,
    max_devices: MaxDevices,
    pseudonymizer: Pseudonymizer,
    stop: CancellationToken,
}

pub(crate) const METRIC_AIR_QS_TOTAL_USERS: &str = "air_qs_total_users";
pub(crate) const METRIC_AIR_QS_MAU_USERS: &str = "air_qs_mau_users";
pub(crate) const METRIC_AIR_QS_WAU_USERS: &str = "air_qs_wau_users";
pub(crate) const METRIC_AIR_QS_DAU_USERS: &str = "air_qs_dau_users";
pub(crate) const METRIC_AIR_ACTIVE_USERS: &str = "air_qs_active_users";

impl BackendService for Qs {
    async fn initialize(
        db_pool: PgPool,
        domain: Fqdn,
        version_policy: VersionPolicy,
        max_devices: u32,
        stop: CancellationToken,
    ) -> Result<Self, ServiceCreationError> {
        let qs = Self::build(db_pool, domain, version_policy, max_devices, stop).await?;
        tokio::spawn(
            qs.stop
                .clone()
                .run_until_cancelled_owned(key_package_backfill::sweep(qs.db_pool.clone())),
        );
        Ok(qs)
    }

    fn describe_metrics() {
        describe_gauge!(METRIC_AIR_QS_TOTAL_USERS, "Number of total users");
        describe_gauge!(
            METRIC_AIR_QS_DAU_USERS,
            "Number of rolling DAU (daily active users)"
        );
        describe_gauge!(
            METRIC_AIR_QS_WAU_USERS,
            "Number of rolling WAU (weekly active users)"
        );
        describe_gauge!(
            METRIC_AIR_QS_MAU_USERS,
            "Number of rolling MAU (monthly active users)"
        );
        describe_gauge!(
            METRIC_AIR_ACTIVE_USERS,
            "Number of currently connetected users"
        );
    }
}

impl Qs {
    /// Builds the QS without starting the key package sweep.
    async fn build(
        db_pool: PgPool,
        domain: Fqdn,
        version_policy: VersionPolicy,
        max_devices: u32,
        stop: CancellationToken,
    ) -> Result<Self, ServiceCreationError> {
        // Check if the requisite key material exists and if it doesn't, generate it.

        let decryption_key_exists = StorableClientIdDecryptionKey::load(&db_pool)
            .await?
            .is_some();
        if !decryption_key_exists {
            StorableClientIdDecryptionKey::generate_and_store(&db_pool)
                .await
                .map_err(|e| ServiceCreationError::InitializationFailed(Box::new(e)))?;
        }

        let queues = Queues::new(db_pool.clone(), stop.clone()).await?;

        Ok(Self {
            domain,
            db_pool,
            queues,
            version_policy,
            max_devices: MaxDevices::new(max_devices),
            pseudonymizer: Pseudonymizer::random(),
            stop,
        })
    }

    #[cfg(feature = "test_utils")]
    pub fn max_devices_handle(&self) -> MaxDevices {
        self.max_devices.clone()
    }

    /// Whether the client record has a push token.
    #[cfg(any(test, feature = "test_utils"))]
    pub async fn client_has_push_token(
        executor: impl sqlx::PgExecutor<'_>,
        client_id: &QsClientId,
    ) -> Result<bool, StorageError> {
        let record = client_record::QsClientRecord::load(executor, client_id).await?;
        Ok(record.is_some_and(|record| record.encrypted_push_token.is_some()))
    }

    pub(crate) fn db_pool(&self) -> &PgPool {
        &self.db_pool
    }

    pub(crate) fn queues(&self) -> &Queues {
        &self.queues
    }

    pub async fn load_user_verifying_key(
        &self,
        qs_user_id: &QsUserId,
    ) -> Result<Option<QsUserVerifyingKey>, StorageError> {
        UserRecord::load_verifying_key(&self.db_pool, qs_user_id).await
    }
}

pub enum Notification {
    Event(DsEventMessage),
    QueueUpdate(QueueMessage),
}

#[derive(Debug)]
pub enum NotifierError {
    ClientNotFound,
}

/// Notifies connected and listening clients about events.
///
/// TODO: This should be unified with push notifications later
#[expect(async_fn_in_trait)]
pub trait Notifier {
    async fn notify(
        &self,
        client_id: &QsClientId,
        notification: Notification,
    ) -> Result<(), NotifierError>;
}

#[derive(Debug, thiserror::Error, Display)]
pub enum PushNotificationError {
    /// {0}
    Other(String),
    /// The push token is invalid: {0}
    InvalidToken(String),
    /// The authorization header is invalid
    InvalidBearer,
    /// Network error: {0}
    NetworkError(String),
    /// Unsupported type of push token
    UnsupportedType,
    /// The JWT token for APNS could not be created: {0}
    JwtCreationError(String),
    /// OAuth error: {0}
    OAuthError(String),
    /// Configuration error: {0}
    InvalidConfiguration(String),
}

pub trait PushNotificationProvider: std::fmt::Debug + Send + Sync + 'static {
    fn push(
        &self,
        push_token: PushToken,
    ) -> impl Future<Output = Result<(), PushNotificationError>> + Send;
}

pub trait QsConnector: Sync + Send + std::fmt::Debug + 'static {
    type EnqueueError: Send + std::error::Error;

    fn dispatch(
        &self,
        message: DsFanOutMessage,
    ) -> impl Future<Output = Result<(), Self::EnqueueError>> + Send + 'static;

    fn user_verifying_key(
        &self,
        qs_user_id: QsUserId,
    ) -> impl Future<Output = Result<Option<QsUserVerifyingKey>, Self::EnqueueError>> + Send + 'static;
}
