// SPDX-FileCopyrightText: 2023 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Server that makes the logic implemented in the backend available to clients via a REST API

#![warn(clippy::large_futures)]

use std::{future, sync::Arc, time::Duration};

use airbackend::{
    auth_service::{AsConnector, AuthService, grpc::GrpcAs},
    ds::{Ds, GrpcDs},
    qs::{
        Qs, QsConnector,
        errors::{AsConnectorError, QsEnqueueError},
        grpc::GrpcQs,
        network_provider::NetworkProvider,
    },
    relay_service::{RelayLimits, Rs, grpc::GrpcRs},
    settings::RateLimitsSettings,
};
use airprotos::{
    auth_service::v1::auth_service_server::AuthServiceServer,
    delivery_service::v1::delivery_service_server::DeliveryServiceServer,
    queue_service::v1::queue_service_server::QueueServiceServer,
    relay_service::v1::relay_service_server::RelayServiceServer,
};
use axum::extract::State;
use connect_info::ConnectInfoInterceptor;
use futures_core::Stream;
#[cfg(target_os = "linux")]
use metrics::{describe_gauge, gauge};
use metrics_exporter_prometheus::{PrometheusBuilder, PrometheusHandle};
use rand::RngExt;
use tokio::{
    io::{AsyncRead, AsyncWrite},
    net::TcpListener,
};
use tokio_util::{sync::CancellationToken, task::TaskTracker};
#[cfg(any(feature = "test_utils", test))]
use tonic::Status;
use tonic::{
    service::{InterceptorLayer, Routes},
    transport::server::{Connected, TcpIncoming},
};
use tonic_health::pb::health_server::{Health, HealthServer};
#[cfg(not(any(feature = "test_utils", test)))]
use tower::layer::util::Identity;
use tower_http::trace::{
    DefaultOnFailure, DefaultOnRequest, DefaultOnResponse, MakeSpan, OnFailure, TraceLayer,
};
use tracing::{Level, Span, enabled, error, field, info, info_span, warn};

use crate::{
    grpc_metrics::GrpcMetricsLayer,
    ip_rate_limit::{AuthFailureLayer, AuthFailureLimiter, MethodLimitRoutes},
};
use tower_http::classify::{GrpcCode, GrpcErrorsAsFailures, GrpcFailureClass, SharedClassifier};

pub mod args;
pub mod as_connector;
pub mod code_command;
pub mod configurations;
mod connect_info;
#[cfg(any(feature = "test_utils", test))]
mod fault_injection;
mod grpc_method_alias;
mod grpc_metrics;
mod ip_rate_limit;
pub mod logging;
pub mod network_provider;
pub mod push_notification_provider;
pub mod qs_connector;
pub mod username_command;

pub struct ServerRunParams<Qc, Ac, Listener> {
    pub listener: Listener,
    pub metrics_listener: Option<TcpListener>,
    pub ds: Ds,
    pub auth_service: AuthService,
    pub as_connector: Ac,
    pub qs: Qs,
    pub qs_connector: Qc,
    pub rs: Rs,
    pub relay_limits: RelayLimits,
    pub rate_limits: RateLimitsSettings,
    pub shutdown: CancellationToken,
}

pub trait Addressed {
    fn local_addr(&self) -> std::io::Result<std::net::SocketAddr>;
}

impl Addressed for TcpListener {
    fn local_addr(&self) -> std::io::Result<std::net::SocketAddr> {
        self.local_addr()
    }
}

pub trait IntoStream {
    type Item: AsyncRead + AsyncWrite + Connected + Unpin + Send + 'static;
    type Error: Into<Box<dyn std::error::Error + Send + Sync>>;
    type Stream: Stream<Item = Result<Self::Item, Self::Error>>;

    fn into_stream(self) -> Self::Stream;
}

impl IntoStream for TcpListener {
    type Item = tokio::net::TcpStream;
    type Error = std::io::Error;
    type Stream = TcpIncoming;

    fn into_stream(self) -> Self::Stream {
        // Disable Nagle's algorithm because it fights with many small writes of gRPC
        TcpIncoming::from(self).with_nodelay(Some(true))
    }
}

/// Logs failed responses, at INFO for `Unavailable` once the server shuts down.
///
/// A shutdown ends every open listen stream with `Unavailable`, which is
/// expected during a rollout and not an error.
#[derive(Clone)]
struct ShutdownAwareOnFailure {
    shutdown: CancellationToken,
}

impl OnFailure<GrpcFailureClass> for ShutdownAwareOnFailure {
    fn on_failure(&mut self, failure: GrpcFailureClass, latency: Duration, span: &Span) {
        let stopped = self.shutdown.is_cancelled()
            && matches!(
                &failure,
                GrpcFailureClass::Status(status) if status.code() == Some(GrpcCode::Unavailable)
            );
        let level = if stopped { Level::INFO } else { Level::ERROR };
        DefaultOnFailure::new()
            .level(level)
            .on_failure(failure, latency, span);
    }
}

/// Configure and run the server application.
pub async fn run<
    Qc: QsConnector<EnqueueError = QsEnqueueError<Np>> + Clone,
    Ac: AsConnector<Error = AsConnectorError> + Clone,
    Np: NetworkProvider,
    L: Addressed + IntoStream,
>(
    ServerRunParams {
        listener,
        metrics_listener,
        ds,
        auth_service,
        qs,
        qs_connector,
        rs,
        relay_limits,
        as_connector,
        rate_limits,
        shutdown,
    }: ServerRunParams<Qc, Ac, L>,
    #[cfg(any(feature = "test_utils", test))] fault_hook: impl Fn(&str) -> Result<(), Status>
    + Clone
    + Send
    + Sync
    + 'static,
) -> impl Future<Output = Result<(), tonic::transport::Error>> {
    let grpc_addr = listener.local_addr().expect("Could not get local address");

    info!(%grpc_addr, "Starting server");

    serve_metrics(metrics_listener);

    // Background task: VOPRF key rotation check.
    // Waits a cooldown period after startup, then checks daily with random
    // jitter to stagger rotation across server instances.
    let rotation_pool = auth_service.db_pool().clone();
    tokio::spawn(shutdown.clone().run_until_cancelled_owned(async move {
        use airbackend::auth_service::privacy_pass::rotate_keys_if_needed;

        let cooldown = Duration::from_secs(15 * 60);
        tokio::time::sleep(cooldown).await;

        loop {
            if let Err(e) = rotate_keys_if_needed(&rotation_pool).await {
                tracing::error!(%e, "VOPRF key rotation check failed");
            }
            let jitter = rand::rng().random_range(0..3600);
            let interval = Duration::from_secs(24 * 60 * 60 + jitter);

            tokio::time::sleep(interval).await;
        }
    }));

    // Background task: drop registration and admission rows no counter can
    // still see, and republish the gate gauge so it does not sit on the last
    // registrant's reading.
    let registration_upkeep = auth_service.clone();
    tokio::spawn(shutdown.clone().run_until_cancelled_owned(async move {
        // Retention is measured in seconds, so a longer interval would keep
        // rows well past the point where any counter can see them.
        const UPKEEP_INTERVAL: Duration = Duration::from_mins(5);
        loop {
            match registration_upkeep.prune_registration_records().await {
                Ok(pruned) => tracing::debug!(pruned, "pruned registration records"),
                Err(error) => tracing::error!(%error, "failed to prune registration records"),
            }
            match registration_upkeep.prune_admission_records().await {
                Ok(pruned) => tracing::debug!(pruned, "pruned admission records"),
                Err(error) => tracing::error!(%error, "failed to prune admission records"),
            }
            registration_upkeep.refresh_registration_gauge().await;
            tokio::time::sleep(UPKEEP_INTERVAL).await;
        }
    }));

    // GRPC server
    info!(?rate_limits, "Applying rate limits");
    let RateLimitsSettings { ip, identity } = rate_limits;

    let detached_tasks = TaskTracker::new();
    let grpc_as =
        GrpcAs::new(auth_service, detached_tasks.clone()).with_identity_limits(identity.clone());
    let grpc_ds = GrpcDs::new(
        ds,
        qs_connector.clone(),
        as_connector,
        detached_tasks.clone(),
    )
    .with_identity_limits(identity.clone());
    let grpc_qs = GrpcQs::new(qs).with_identity_limits(identity);
    let grpc_rs = GrpcRs::new(rs, relay_limits, qs_connector);

    let health_service = configure_health_service::<Qc, Ac, Np>().await;

    for method in ip.unknown_methods() {
        warn!(
            method,
            "Ignoring rate limit per address of a method without one"
        );
    }
    let as_server = AuthServiceServer::new(grpc_as);
    let ds_server = DeliveryServiceServer::new(grpc_ds);
    let qs_server = QueueServiceServer::new(grpc_qs);
    let routes = Routes::new(health_service)
        .add_service(as_server.clone())
        .add_service(ds_server.clone())
        .add_service(qs_server.clone())
        .add_service(RelayServiceServer::new(grpc_rs));
    let (routes, method_limiters) = MethodLimitRoutes::new(routes, ip.method_limits())
        .limit(as_server)
        .limit(ds_server)
        .limit(qs_server)
        .finish();
    let auth_failure_limiter = Arc::new(AuthFailureLimiter::new(ip.auth_failure_limit()));

    // task cleaning up limiter tokens
    let retained = auth_failure_limiter.clone();
    tokio::spawn(shutdown.clone().run_until_cancelled_owned(async move {
        loop {
            tokio::time::sleep(Duration::from_secs(60)).await;
            method_limiters.retain_recent();
            retained.retain_recent();
        }
    }));

    #[cfg(any(feature = "test_utils", test))]
    let (rpc_path_layer, fault_layer) = (
        fault_injection::rpc_path_layer(),
        InterceptorLayer::new(fault_injection::interceptor(fault_hook)),
    );
    #[cfg(not(any(feature = "test_utils", test)))]
    let (rpc_path_layer, fault_layer) = (Identity::new(), Identity::new());

    let serve = tonic::transport::Server::builder()
        // Rare, since a PING wakes the radio of a phone that is connected directly. Listen
        // keep-alives hold idle connections open.
        .http2_keepalive_interval(Some(Duration::from_secs(300)))
        .http2_keepalive_timeout(Some(Duration::from_secs(20)))
        .layer(grpc_method_alias::layer())
        .layer(rpc_path_layer)
        .layer(fault_layer)
        .layer(InterceptorLayer::new(ConnectInfoInterceptor))
        .layer(GrpcMetricsLayer::new())
        .layer(
            // Codes the DS, QS and AS return as business outcomes (unknown
            // users, wrong epochs, quotas, bad credentials, evicted listens)
            // are not failures. Internal, Unknown and Unavailable stay
            // failures.
            TraceLayer::new(SharedClassifier::new(
                GrpcErrorsAsFailures::new()
                    .with_success(GrpcCode::InvalidArgument)
                    .with_success(GrpcCode::NotFound)
                    .with_success(GrpcCode::AlreadyExists)
                    .with_success(GrpcCode::FailedPrecondition)
                    .with_success(GrpcCode::ResourceExhausted)
                    .with_success(GrpcCode::Unauthenticated)
                    .with_success(GrpcCode::Aborted),
            ))
            .make_span_with(MakeRequestSpan)
            .on_request(DefaultOnRequest::new().level(Level::INFO))
            .on_failure(ShutdownAwareOnFailure {
                shutdown: shutdown.clone(),
            })
            .on_response(
                DefaultOnResponse::new()
                    .level(Level::INFO)
                    .include_headers(enabled!(Level::DEBUG)),
            ),
        )
        .layer(AuthFailureLayer::new(auth_failure_limiter))
        .add_routes(routes.prepare())
        .serve_with_incoming_shutdown(listener.into_stream(), shutdown.cancelled_owned());

    async move {
        let served = serve.await;
        // The graceful shutdown waits for open connections, but not for work
        // a request detached from its connection.
        let pending = detached_tasks.len();
        if pending > 0 {
            info!(pending, "Waiting for detached request tasks");
        }
        detached_tasks.close();
        detached_tasks.wait().await;
        served
    }
}

/// Like `DefaultMakeSpan`, plus a `client_version` field the services record
/// once they have read the client metadata in `verify_client_version`.
#[derive(Clone)]
struct MakeRequestSpan;

impl<B> MakeSpan<B> for MakeRequestSpan {
    fn make_span(&mut self, request: &tonic::codegen::http::Request<B>) -> Span {
        let span = info_span!(
            "request",
            method = %request.method(),
            uri = %request.uri(),
            version = ?request.version(),
            client_version = field::Empty,
            headers = field::Empty,
        );
        if enabled!(Level::DEBUG) {
            span.record("headers", field::debug(request.headers()));
        }
        span
    }
}

fn serve_metrics(metrics_listener: Option<TcpListener>) {
    GrpcMetricsLayer::describe_metrics();
    ip_rate_limit::describe_metrics();
    if let Some(listener) = metrics_listener {
        let addr = listener.local_addr().expect("Could not get local address");

        let recorder = PrometheusBuilder::new().build_recorder();
        let handle = recorder.handle();
        metrics::set_global_recorder(recorder).expect("metrics already set");

        let router = axum::Router::new().route(
            "/metrics",
            axum::routing::get(|State(handle): State<PrometheusHandle>| {
                future::ready(handle.render())
            })
            .with_state(handle.clone()),
        );

        const UPKEEP_TIMEOUT: Duration = Duration::from_secs(5);
        tokio::spawn(async move {
            loop {
                tokio::time::sleep(UPKEEP_TIMEOUT).await;
                handle.run_upkeep();
            }
        });

        #[cfg(target_os = "linux")]
        tokio::spawn(async move {
            describe_gauge!(
                "air_server_memory_used_bytes",
                "Bytes actively allocated by the application"
            );
            describe_gauge!(
                "air_server_memory_free_bytes",
                "Bytes held by allocator but not in use"
            );
            describe_gauge!("air_server_memory_mmap_bytes", "Bytes allocated via mmap");
            loop {
                tokio::time::sleep(Duration::from_secs(10)).await;
                // Safety: mallinfo2 is always safe to call because it does not
                // modify any memory.
                let info = unsafe { libc::mallinfo2() };
                gauge!("air_server_memory_used_bytes").set(info.uordblks as f64);
                gauge!("air_server_memory_free_bytes").set(info.fordblks as f64);
                gauge!("air_server_memory_mmap_bytes").set(info.hblkhd as f64);
            }
        });

        tokio::spawn(async move {
            info!(%addr, "Serving metrics");
            if let Err(error) = axum::serve(listener, router.into_make_service()).await {
                error!(%error, "Metrics server stopped");
            }
        });
    }
}

async fn configure_health_service<
    Qc: QsConnector<EnqueueError = QsEnqueueError<Np>> + Clone,
    Ac: AsConnector<Error = AsConnectorError> + Clone,
    Np: NetworkProvider,
>() -> HealthServer<impl Health> {
    let (reporter, service) = tonic_health::server::health_reporter();
    reporter.set_serving::<AuthServiceServer<GrpcAs>>().await;
    reporter
        .set_serving::<DeliveryServiceServer<GrpcDs<Qc, Ac>>>()
        .await;
    reporter.set_serving::<QueueServiceServer<GrpcQs>>().await;
    service
}
