// SPDX-FileCopyrightText: 2023 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Client API for the queuing service (QS)

use aircommon::{
    LibraryError,
    crypto::{
        RatchetEncryptionKey,
        kdf::keys::RatchetSecret,
        signatures::{
            keys::{QsClientSigningKey, QsClientVerifyingKey, QsUserSigningKey},
            signable::Signable,
        },
    },
    identifiers::{QsClientId, QsUserId},
    messages::{
        FriendshipToken,
        client_qs::{
            CreateClientRecordResponse, CreateUserRecordResponse, EncryptionKeyResponse,
            KeyPackageResponseIn,
        },
        push_token::EncryptedPushToken,
    },
    utils::{CancellableStream, CancellingStream, KeepAliveStream},
    virtual_client::KeyPackageBatchId,
};
use airprotos::{
    common::v1::{StatusDetails, StatusDetailsCode},
    queue_service::v1::{
        AckListenRequest, ApqKeyPackageRequest, CreateClientPayload, DeleteClientPayload,
        DeleteUserPayload, FetchListenRequest, InitListenPayload, KeepAliveListenRequest,
        ListenResponse, PublishApqKeyPackagesPayload, PublishKeyPackagesPayload,
        ReportClientStateListenRequest, StageKeyPackagesPayload, UpdateClientPayload,
        UpdateUserPayload, listen_request,
    },
};
use airprotos::{
    queue_service::v1::{
        CreateUserRequest, KeyPackageRequest, ListenRequest, QsEncryptionKeyRequest,
    },
    validation::{MissingFieldError, MissingFieldExt},
};
use apqmls::messages::{ApqKeyPackage, ApqKeyPackageIn};
use mls_assist::openmls::prelude::KeyPackage;
use std::time::Duration;

use futures_util::future::Either;
use thiserror::Error;
use tokio::sync::mpsc;
use tokio_stream::{Stream, StreamExt, wrappers::ReceiverStream};
use tokio_util::sync::CancellationToken;
use tonic::Status;
use tracing::{debug, error};

use crate::{
    ApiClient, ClassifyRequestError, LISTEN_KEEPALIVE_INTERVAL, RequestErrorKind, classify_status,
};

#[derive(Error, Debug)]
pub enum QsRequestError {
    #[error("Library Error")]
    LibraryError,
    #[error(transparent)]
    Tls(#[from] tls_codec::Error),
    #[error("received an unexpected response")]
    UnexpectedResponse,
    #[error(transparent)]
    Tonic(#[from] tonic::Status),
    #[error("missing field in response: {0}")]
    MissingField(#[from] MissingFieldError<&'static str>),
}

impl From<LibraryError> for QsRequestError {
    fn from(_: LibraryError) -> Self {
        Self::LibraryError
    }
}

impl ClassifyRequestError for QsRequestError {
    fn kind(&self) -> RequestErrorKind {
        match self {
            Self::Tonic(status) => classify_status(status),
            Self::LibraryError
            | Self::Tls(_)
            | Self::UnexpectedResponse
            | Self::MissingField(_) => RequestErrorKind::Rejected,
        }
    }
}

impl QsRequestError {
    pub fn is_unsupported_version(&self) -> bool {
        match self {
            Self::Tonic(status) => {
                status.code() == tonic::Code::FailedPrecondition
                    && StatusDetails::from_status(status)
                        .map(|details| details.code() == StatusDetailsCode::VersionUnsupported)
                        .unwrap_or(false)
            }
            _ => false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QueueKeepAlive {
    /// The client sends keep-alives.
    Client,
    /// The server sends a keep-alive after this interval without other
    /// responses, and the client sends nothing while idle.
    Server(Duration),
}

impl ApiClient {
    pub async fn qs_create_user(
        &self,
        friendship_token: FriendshipToken,
        client_record_auth_key: QsClientVerifyingKey,
        queue_encryption_key: RatchetEncryptionKey,
        encrypted_push_token: Option<EncryptedPushToken>,
        initial_ratchet_key: RatchetSecret,
        signing_key: &QsUserSigningKey,
    ) -> Result<CreateUserRecordResponse, QsRequestError> {
        let request = CreateUserRequest {
            client_metadata: Some(self.metadata().clone()),
            user_record_auth_key: Some(signing_key.verifying_key().clone().into()),
            friendship_token: Some(friendship_token.into()),
            client_record_auth_key: Some(client_record_auth_key.into()),
            queue_encryption_key: Some(queue_encryption_key.into()),
            encrypted_push_token: encrypted_push_token.map(From::from),
            initial_ratched_secret: Some(initial_ratchet_key.into()),
        };
        let response = self
            .qs_grpc_client()
            .create_user(request)
            .await?
            .into_inner();
        Ok(CreateUserRecordResponse {
            user_id: response
                .user_id
                .ok_or_missing_field("user_id")?
                .try_into()
                .map_err(|error| {
                    error!(%error, "invalid user_id in response");
                    QsRequestError::UnexpectedResponse
                })?,
            qs_client_id: response
                .client_id
                .ok_or_missing_field("client_id")?
                .try_into()
                .map_err(|error| {
                    error!(%error, "invalid client_id in response");
                    QsRequestError::UnexpectedResponse
                })?,
        })
    }

    pub async fn qs_update_user(
        &self,
        sender: QsUserId,
        friendship_token: FriendshipToken,
        signing_key: &QsUserSigningKey,
    ) -> Result<(), QsRequestError> {
        let payload = UpdateUserPayload {
            client_metadata: Some(self.metadata().clone()),
            sender: Some(sender.into()),
            user_record_auth_key: Some(signing_key.verifying_key().clone().into()),
            friendship_token: Some(friendship_token.into()),
        };
        let request = payload.sign(signing_key)?;
        self.qs_grpc_client().update_user(request).await?;
        Ok(())
    }

    pub async fn qs_delete_user(
        &self,
        sender: QsUserId,
        signing_key: &QsUserSigningKey,
    ) -> Result<(), QsRequestError> {
        let payload = DeleteUserPayload {
            client_metadata: Some(self.metadata().clone()),
            sender: Some(sender.into()),
        };
        let request = payload.sign(signing_key)?;
        self.qs_grpc_client().delete_user(request).await?;
        Ok(())
    }

    pub async fn qs_create_client(
        &self,
        sender: QsUserId,
        client_record_auth_key: QsClientVerifyingKey,
        queue_encryption_key: RatchetEncryptionKey,
        encrypted_push_token: Option<EncryptedPushToken>,
        initial_ratchet_key: RatchetSecret,
        signing_key: &QsUserSigningKey,
    ) -> Result<CreateClientRecordResponse, QsRequestError> {
        let payload = CreateClientPayload {
            client_metadata: Some(self.metadata().clone()),
            sender: Some(sender.into()),
            client_record_auth_key: Some(client_record_auth_key.into()),
            queue_encryption_key: Some(queue_encryption_key.into()),
            encrypted_push_token: encrypted_push_token.map(|token| token.into()),
            initial_ratched_secret: Some(initial_ratchet_key.into()),
        };
        let request = payload.sign(signing_key)?;
        let response = self
            .qs_grpc_client()
            .create_client(request)
            .await?
            .into_inner();
        Ok(CreateClientRecordResponse {
            qs_client_id: response
                .client_id
                .ok_or_missing_field("client_id")?
                .try_into()
                .map_err(|error| {
                    error!(%error, "invalid client_id in response");
                    QsRequestError::UnexpectedResponse
                })?,
        })
    }

    pub async fn qs_update_client(
        &self,
        sender: QsClientId,
        queue_encryption_key: RatchetEncryptionKey,
        encrypted_push_token: Option<EncryptedPushToken>,
        signing_key: &QsClientSigningKey,
    ) -> Result<(), QsRequestError> {
        let payload = UpdateClientPayload {
            client_metadata: Some(self.metadata().clone()),
            sender: Some(sender.into()),
            client_record_auth_key: Some(signing_key.verifying_key().clone().into()),
            queue_encryption_key: Some(queue_encryption_key.into()),
            encrypted_push_token: encrypted_push_token.map(|token| token.into()),
        };
        let request = payload.sign(signing_key)?;
        self.qs_grpc_client().update_client(request).await?;
        Ok(())
    }

    pub async fn qs_delete_client(
        &self,
        sender: QsClientId,
        signing_key: &QsClientSigningKey,
    ) -> Result<(), QsRequestError> {
        let payload = DeleteClientPayload {
            client_metadata: Some(self.metadata().clone()),
            sender: Some(sender.into()),
        };
        let request = payload.sign(signing_key)?;
        self.qs_grpc_client().delete_client(request).await?;
        Ok(())
    }

    pub async fn qs_publish_key_packages(
        &self,
        sender: QsClientId,
        key_packages: Vec<KeyPackage>,
        signing_key: &QsClientSigningKey,
    ) -> Result<(), QsRequestError> {
        let payload = PublishKeyPackagesPayload {
            client_metadata: Some(self.metadata().clone()),
            client_id: Some(sender.into()),
            key_packages: key_packages
                .into_iter()
                .map(|key_package| key_package.try_into())
                .collect::<Result<Vec<_>, _>>()?,
        };
        let request = payload.sign(signing_key)?;
        self.qs_grpc_client().publish_key_packages(request).await?;
        Ok(())
    }

    pub async fn qs_publish_apq_key_packages(
        &self,
        sender: QsClientId,
        key_packages: Vec<ApqKeyPackage>,
        signing_key: &QsClientSigningKey,
    ) -> Result<(), QsRequestError> {
        let payload = PublishApqKeyPackagesPayload {
            client_metadata: Some(self.metadata().clone()),
            client_id: Some(sender.into()),
            apq_key_packages: key_packages
                .into_iter()
                .map(|key_package| key_package.try_into())
                .collect::<Result<Vec<_>, _>>()?,
        };
        let request = payload.sign(signing_key)?;
        self.qs_grpc_client()
            .publish_apq_key_packages(request)
            .await?;
        Ok(())
    }

    pub async fn qs_stage_key_packages(
        &self,
        client_id: QsClientId,
        batch_id: &KeyPackageBatchId,
        key_packages: Vec<KeyPackage>,
        apq_key_packages: Vec<ApqKeyPackage>,
        signing_key: &QsClientSigningKey,
    ) -> Result<(), QsRequestError> {
        let payload = StageKeyPackagesPayload {
            client_metadata: Some(self.metadata().clone()),
            client_id: Some(client_id.into()),
            epoch_id: batch_id.epoch_id.as_bytes().to_vec(),
            leaf_index: batch_id.leaf_index.u32(),
            generation: batch_id.generation,
            key_packages: key_packages
                .into_iter()
                .map(|key_package| key_package.try_into())
                .collect::<Result<Vec<_>, _>>()?,
            apq_key_packages: apq_key_packages
                .into_iter()
                .map(|key_package| key_package.try_into())
                .collect::<Result<Vec<_>, _>>()?,
        };
        let request = payload.sign(signing_key)?;
        self.qs_grpc_client().stage_key_packages(request).await?;
        Ok(())
    }

    pub async fn qs_key_package(
        &self,
        sender: FriendshipToken,
    ) -> Result<KeyPackageResponseIn, QsRequestError> {
        let request = KeyPackageRequest {
            client_metadata: Some(self.metadata().clone()),
            sender: Some(sender.into()),
        };
        let response = self
            .qs_grpc_client()
            .key_package(request)
            .await?
            .into_inner();
        let key_package = response
            .key_package
            .ok_or_missing_field("key_package")?
            .try_into()
            .map_err(|error| {
                error!(%error, "invalid key_package in response");
                QsRequestError::UnexpectedResponse
            })?;
        Ok(KeyPackageResponseIn { key_package })
    }

    pub async fn qs_apq_key_package(
        &self,
        sender: FriendshipToken,
    ) -> Result<ApqKeyPackageIn, QsRequestError> {
        let request = ApqKeyPackageRequest {
            client_metadata: Some(self.metadata().clone()),
            sender: Some(sender.into()),
        };
        let response = self
            .qs_grpc_client()
            .apq_key_package(request)
            .await?
            .into_inner();
        let key_package = response
            .key_package
            .ok_or_missing_field("key_package")?
            .try_into()
            .map_err(|error| {
                error!(%error, "invalid key_package in response");
                QsRequestError::UnexpectedResponse
            })?;
        Ok(key_package)
    }

    pub async fn qs_encryption_key(&self) -> Result<EncryptionKeyResponse, QsRequestError> {
        let request = QsEncryptionKeyRequest {
            client_metadata: Some(self.metadata().clone()),
        };
        let response = self
            .qs_grpc_client()
            .qs_encryption_key(request)
            .await?
            .into_inner();
        let encryption_key = response
            .encryption_key
            .ok_or_missing_field("encryption_key")?
            .try_into()
            .map_err(|error| {
                error!(%error, "invalid encryption_key in response");
                QsRequestError::UnexpectedResponse
            })?;
        Ok(EncryptionKeyResponse { encryption_key })
    }

    /// Listens to the event queue of the given client.
    ///
    /// Only events with a sequence number greater than or equal to the given sequence number are
    /// returned. The server can safely discard events with a sequence number lower than the one
    /// specified.
    ///
    /// Returns a stream of [`ListenResponse`]s and a [`QsListenResponder`].
    ///
    /// The connection to server is bound to the lifetime of the stream. When the stream has ended
    /// or is dropped, the connection is closed. In this case, the [`QsListenResponder`] is closed.
    pub async fn qs_listen_queue(
        &self,
        client_id: QsClientId,
        sequence_number_start: u64,
        signing_key: &QsClientSigningKey,
        keep_alive: QueueKeepAlive,
    ) -> Result<
        (
            impl Stream<Item = Result<ListenResponse, Status>> + use<>,
            QsListenResponder,
        ),
        QsRequestError,
    > {
        let init_payload = InitListenPayload {
            client_metadata: Some(self.metadata().clone()),
            client_id: Some(client_id.into()),
            sequence_number_start,
            keep_alive_interval_secs: match keep_alive {
                QueueKeepAlive::Client => 0,
                QueueKeepAlive::Server(interval) => {
                    interval.as_secs().try_into().unwrap_or(u32::MAX)
                }
            },
        };
        let init_request = init_payload.sign(signing_key)?;
        let init_request = ListenRequest {
            request: Some(listen_request::Request::Init(init_request)),
        };

        const RESPONSE_CHANNEL_BUFFER_SIZE: usize = 16; // not too big for applying backpressure

        let (tx, rx) = mpsc::channel::<ListenRequest>(RESPONSE_CHANNEL_BUFFER_SIZE);

        // Cancels the requests stream when the responses stream is ended or was dropped
        let cancel = CancellationToken::new();

        let requests = tokio_stream::once(init_request).chain(ReceiverStream::new(rx));
        let requests = match keep_alive {
            QueueKeepAlive::Server(_) => Either::Left(requests),
            QueueKeepAlive::Client => Either::Right(KeepAliveStream::new(
                requests,
                LISTEN_KEEPALIVE_INTERVAL,
                || ListenRequest {
                    request: Some(listen_request::Request::KeepAlive(
                        KeepAliveListenRequest {},
                    )),
                },
            )),
        };
        let requests = CancellableStream::new(requests, cancel.clone());

        let response = self.qs_grpc_client().listen(requests).await?;
        let responses = response.into_inner();

        let stream = CancellingStream::new(responses, cancel);
        let responder = QsListenResponder { tx };

        Ok((stream, responder))
    }
}

/// Sends responses to the QS listening stream.
#[derive(Debug, Clone)]
pub struct QsListenResponder {
    tx: mpsc::Sender<ListenRequest>,
}

impl QsListenResponder {
    /// Half-closes the request stream and waits for the server to confirm that all previously sent
    /// requests were processed by closing the response stream with OK. For this stream, that means
    /// all sent acks are durable.
    ///
    /// `stream` must be the response stream corresponding to this responder. The request stream is
    /// only half-closed when this is the last clone of the responder.
    pub async fn close(
        self,
        stream: &mut (impl Stream<Item = Result<ListenResponse, Status>> + Unpin),
    ) {
        drop(self);
        crate::await_close_confirmation(stream).await;
    }

    /// Acknowledges that the client has received events up to the given sequence number.
    ///
    /// The server can safely discard events with a sequence number lower than the one specified.
    pub async fn ack(&self, up_to_sequence_number: u64) {
        let _ignore_closed_tx = self
            .tx
            .send(ListenRequest {
                request: Some(listen_request::Request::Ack(AckListenRequest {
                    up_to_sequence_number,
                })),
            })
            .await;
    }

    /// Asks the QS to fetch the next batch of events.
    ///
    /// After calling this function, the QS will send the next batch of events to the client over
    /// the open stream, or a sentinel (empty) event if there are no events in the queue.
    pub async fn fetch(&self) {
        let _ignore_closed_tx = self
            .tx
            .send(ListenRequest {
                request: Some(listen_request::Request::Fetch(FetchListenRequest {})),
            })
            .await;
    }

    /// Replaces the client state that the QS relays to sibling clients.
    pub async fn report_client_state(&self, encrypted_blob: Vec<u8>) {
        debug!("reporting encrypted client state");
        let _ignore_closed_tx = self
            .tx
            .send(ListenRequest {
                request: Some(listen_request::Request::ClientState(
                    ReportClientStateListenRequest { encrypted_blob },
                )),
            })
            .await;
    }
}
