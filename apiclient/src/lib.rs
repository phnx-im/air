// SPDX-FileCopyrightText: 2023 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Client for the server gRPC API

use std::{error::Error as _, io, iter, sync::Arc, time::Duration};

use aircommon::identifiers::Fqdn;
use airprotos::{
    auth_service::v1::auth_service_client::AuthServiceClient,
    common::v1::{ClientMetadata, StatusDetails, Version, status_details::Detail},
    delivery_service::v1::delivery_service_client::DeliveryServiceClient,
    queue_service::v1::queue_service_client::QueueServiceClient,
    relay_service::v1::relay_service_client::RelayServiceClient,
};
use thiserror::Error;
use tokio::time::timeout;
use tokio_stream::{Stream, StreamExt};
use tonic::{
    Code, Status,
    transport::{Channel, ClientTlsConfig, Endpoint, Uri},
};
use tracing::{info, warn};
use url::{Host, Url};

pub mod as_api;
pub mod ds_api;
mod metadata;
pub mod qs_api;
pub mod rs_api;

/// Interval after which the client sends a keep-alive on an idle listen stream.
pub(crate) const LISTEN_KEEPALIVE_INTERVAL: Duration = Duration::from_secs(30);

/// Waits for the server to close the response stream after the request stream was half-closed.
///
/// The server closes the response stream with OK only after it has processed all requests sent
/// before the half-close. A non-OK status or a timeout means that the last requests may not have
/// been processed.
pub(crate) async fn await_close_confirmation<T>(
    stream: &mut (impl Stream<Item = Result<T, Status>> + Unpin),
) {
    const CLOSE_CONFIRMATION_TIMEOUT: Duration = Duration::from_secs(5);
    let drain = async {
        while let Some(item) = stream.next().await {
            match item {
                // Late response => ignored, the server owes us nothing here
                Ok(_) => continue,
                Err(error) => {
                    warn!(%error, "listen stream did not close with OK");
                    break;
                }
            }
        }
    };
    if timeout(CLOSE_CONFIRMATION_TIMEOUT, drain).await.is_err() {
        warn!("timeout waiting for listen stream to close");
    }
}

/// The port used for localhost connections.
///
/// Also see server's listen configuration.
const LOCALHOST_PORT: u16 = 8080;

/// Errors that can occur when creating an API client.
#[derive(Error, Debug)]
pub enum ApiClientInitError {
    #[error("Failed to parse URL {0}")]
    UrlParsingError(String),
    #[error("Invalid URL {0}")]
    InvalidUrl(String),
    #[error(transparent)]
    TonicTransport(#[from] tonic::transport::Error),
}

/// ApiClient is a thin wrapper around the gRPC clients.
///
/// It exposes a single function for each API endpoint. Internally, it holds a single TCP
/// connection to the server.
#[derive(Debug, Clone)]
pub struct ApiClient {
    inner: Arc<ApiClientInner>,
}

#[derive(Debug)]
struct ApiClientInner {
    as_grpc_client: AuthServiceClient<Channel>,
    qs_grpc_client: QueueServiceClient<Channel>,
    ds_grpc_client: DeliveryServiceClient<Channel>,
    rs_grpc_client: RelayServiceClient<Channel>,
}

/// Configuration of the connection to the server.
#[derive(Debug, Clone, Copy)]
pub struct ConnectionConfig {
    /// Interval of HTTP/2 PINGs, none if `None`.
    ///
    /// A phone listening in the background sends none, since every packet it
    /// sends wakes the radio.
    pub http2_keep_alive: Option<Duration>,
}

impl Default for ConnectionConfig {
    fn default() -> Self {
        Self {
            http2_keep_alive: Some(Duration::from_secs(30)),
        }
    }
}

impl ApiClient {
    pub fn with_endpoint(url: &Url) -> Result<Self, ApiClientInitError> {
        Self::with_config(url, ConnectionConfig::default())
    }

    pub fn with_config(url: &Url, config: ConnectionConfig) -> Result<Self, ApiClientInitError> {
        info!(%url, ?config, "Connecting lazily to GRPC server");
        let uri: Uri = url
            .as_str()
            .parse()
            .map_err(|_| ApiClientInitError::InvalidUrl(url.to_string()))?;
        let mut endpoint = Endpoint::from(uri)
            .tls_config(ClientTlsConfig::new().with_webpki_roots())?
            .connect_timeout(Duration::from_secs(10))
            .timeout(Duration::from_secs(30));
        if let Some(interval) = config.http2_keep_alive {
            endpoint = endpoint.http2_keep_alive_interval(interval);
        }
        let channel = endpoint.connect_lazy();
        let as_grpc_client = AuthServiceClient::new(channel.clone());
        let ds_grpc_client = DeliveryServiceClient::new(channel.clone());
        let qs_grpc_client = QueueServiceClient::new(channel.clone());
        let rs_grpc_client = RelayServiceClient::new(channel);

        Ok(Self {
            inner: Arc::new(ApiClientInner {
                as_grpc_client,
                qs_grpc_client,
                ds_grpc_client,
                rs_grpc_client,
            }),
        })
    }

    pub fn with_domain(domain: &Fqdn) -> Result<Self, ApiClientInitError> {
        Self::with_endpoint(&domain_url(domain)?)
    }

    pub(crate) fn as_grpc_client(&self) -> AuthServiceClient<Channel> {
        self.inner.as_grpc_client.clone()
    }

    pub(crate) fn qs_grpc_client(&self) -> QueueServiceClient<Channel> {
        self.inner.qs_grpc_client.clone()
    }

    pub(crate) fn ds_grpc_client(&self) -> DeliveryServiceClient<Channel> {
        self.inner.ds_grpc_client.clone()
    }

    pub(crate) fn rs_grpc_client(&self) -> RelayServiceClient<Channel> {
        self.inner.rs_grpc_client.clone()
    }

    pub fn version() -> &'static Version {
        &metadata::VERSION
    }

    pub(crate) fn metadata(&self) -> ClientMetadata {
        ClientMetadata {
            version: Some(Self::version().clone()),
        }
    }
}

/// What a failed request means, independent of the service.
#[derive(Debug, Clone, Copy)]
pub enum RequestErrorKind {
    /// The server did not process the request.
    RateLimited { retry_after: Option<Duration> },
    /// Unknown whether the server received the request.
    Network,
    /// Resource not found.
    NotFound,
    /// The group is closed and takes no more messages, see
    /// `StatusDetailsCode::GroupClosed`.
    GroupClosed,
    /// The server refused the request, resending it won't help.
    Rejected,
    /// The server failed to handle the request, a retry may succeed.
    ServerError,
}

pub trait ClassifyRequestError {
    fn kind(&self) -> RequestErrorKind;
}

/// The single place that knows gRPC codes, status details and
/// `retry-after`.
pub(crate) fn classify_status(status: &Status) -> RequestErrorKind {
    match status.code() {
        // rate limiting or specific conditions of resource exhaustion
        Code::ResourceExhausted => {
            if status.details().is_empty() {
                RequestErrorKind::RateLimited {
                    retry_after: retry_after(status),
                }
            } else {
                match StatusDetails::from_status(status).and_then(|details| details.detail) {
                    // A limit of the user, not a load problem of the server
                    Some(Detail::DeviceLimitReached(_)) => RequestErrorKind::Rejected,
                    // The quota of a single operation type, it must not back off
                    // every other request of the client
                    Some(Detail::TokenQuotaExceeded(_)) => RequestErrorKind::Rejected,
                    // A limit of the user, which retrying soon does not lift
                    Some(Detail::UploadQuotaExceeded(_)) => RequestErrorKind::Rejected,
                    // Never sent with this code
                    Some(
                        Detail::VersionUnsupported(_)
                        | Detail::AttachmentTooLarge(_)
                        | Detail::WrongEpoch(_)
                        | Detail::UncommittedSelfRemove(_)
                        | Detail::GenerationCollision(_)
                        | Detail::GroupClosed(_),
                    ) => RequestErrorKind::Rejected,
                    // Details we cannot decode, e.g. from a newer server
                    None => RequestErrorKind::ServerError,
                }
            }
        }
        Code::FailedPrecondition => {
            match StatusDetails::from_status(status).and_then(|details| details.detail) {
                Some(Detail::VersionUnsupported(_)) => RequestErrorKind::Rejected,
                Some(_) | None => RequestErrorKind::ServerError,
            }
        }
        Code::Unavailable | Code::DeadlineExceeded | Code::Cancelled => RequestErrorKind::Network,
        // tonic reports transport failures it cannot map to a code as unknown
        Code::Unknown
            if iter::successors(status.source(), |&error| error.source())
                .any(|error| error.is::<io::Error>()) =>
        {
            RequestErrorKind::Network
        }
        Code::NotFound => {
            match StatusDetails::from_status(status).and_then(|details| details.detail) {
                Some(Detail::GroupClosed(_)) => RequestErrorKind::GroupClosed,
                Some(_) | None => RequestErrorKind::NotFound,
            }
        }
        Code::Internal | Code::Unknown | Code::Aborted | Code::DataLoss => {
            RequestErrorKind::ServerError
        }
        Code::Ok
        | Code::InvalidArgument
        | Code::AlreadyExists
        | Code::PermissionDenied
        | Code::OutOfRange
        | Code::Unimplemented
        | Code::Unauthenticated => RequestErrorKind::Rejected,
    }
}

/// The `retry-after` metadata of a status in whole seconds.
fn retry_after(status: &Status) -> Option<Duration> {
    let secs = status.metadata().get("retry-after")?.to_str().ok()?;
    secs.trim().parse().ok().map(Duration::from_secs)
}

/// The gRPC endpoint of `domain`
pub fn domain_url(domain: &Fqdn) -> Result<Url, ApiClientInitError> {
    let domain_str = if domain.is_localhost() {
        format!("http://localhost:{LOCALHOST_PORT}")
    } else if domain == &Fqdn::from(Host::Domain("air.ms".to_string())) {
        // Rewrite the domain to the production endpoint.
        //
        // At somepoint, we will discover the production endpoint e.g. via DNS or a .well-known
        // endpoint.
        "https://prod.air.ms".to_string()
    } else {
        format!("https://{domain}")
    };
    domain_str
        .parse()
        .map_err(|_| ApiClientInitError::InvalidUrl(domain_str))
}
