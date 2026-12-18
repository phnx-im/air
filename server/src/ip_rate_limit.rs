// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Rate limits per client address.
//!
//! Only methods that do not authenticate as an identity have a limit per
//! address. Authenticated requests are limited per identity in the backend, so
//! clients behind a shared address, e.g. at a conference, do not share one.
//!
//! Requests that fail to authenticate are counted per address and method. Once
//! an address used up its allowance for a method, its requests to that method
//! are rejected before they reach the handler, which would look up the claimed
//! identity.

use std::{
    collections::HashMap,
    convert::Infallible,
    num::NonZeroU32,
    pin::Pin,
    sync::{Arc, Mutex},
    task::{Context, Poll, ready},
    time::Duration,
};

use airbackend::{
    client_ip::{ClientIp, IpBucket},
    rate_limiter::is_auth_failure,
    settings::{BurstLimit, IpMethodLimit},
};
use governor::{
    Quota, RateLimiter,
    clock::{Clock, DefaultClock, Reference},
    middleware::NoOpMiddleware,
    state::keyed::DefaultKeyedStateStore,
};
use metrics::{counter, describe_counter};
use pin_project::pin_project;
use tonic::{
    Status,
    body::Body,
    codegen::http::{Request, Response},
    metadata::MetadataValue,
    server::NamedService,
    service::Routes,
};
use tower::{Layer, Service, ServiceExt};
use tower_governor::{
    GovernorLayer,
    governor::{GovernorConfig, GovernorConfigBuilder, SharedRateLimiter},
};

use crate::connect_info::ClientIpExtractor;

const METRIC_REJECTED: &str = "air_auth_failure_rate_limited_total";

pub(crate) fn describe_metrics() {
    describe_counter!(
        METRIC_REJECTED,
        "Requests rejected after too many failed authentications from their client address, \
            by gRPC method"
    );
}

/// Routes each method with a limit through a limiter of its own.
///
/// The route of a method takes precedence over the route of its service.
pub(crate) struct MethodLimitRoutes {
    router: axum::Router,
    limits: Vec<IpMethodLimit>,
    limiters: Vec<SharedRateLimiter<IpBucket, NoOpMiddleware>>,
}

impl MethodLimitRoutes {
    pub(crate) fn new(routes: Routes, limits: Vec<IpMethodLimit>) -> Self {
        Self {
            router: routes.into_axum_router(),
            limits,
            limiters: Vec::new(),
        }
    }

    /// Adds the routes of the limited methods of `svc`.
    pub(crate) fn limit<S>(mut self, svc: S) -> Self
    where
        S: Service<Request<Body>, Response = Response<Body>, Error = Infallible>
            + NamedService
            + Clone
            + Send
            + Sync
            + 'static,
        S::Future: Send + 'static,
    {
        let (limits, others) = self
            .limits
            .into_iter()
            .partition(|limit| limit.service == S::NAME);
        self.limits = others;
        for IpMethodLimit { method, limit, .. } in limits {
            let Some(config) = governor_config(limit) else {
                continue;
            };
            self.limiters.push(config.limiter().clone());
            let limited = GovernorLayer::new(config)
                .layer(svc.clone())
                .map_request(|request: Request<axum::body::Body>| request.map(Body::new));
            self.router = self
                .router
                .route_service(&format!("/{}/{method}", S::NAME), limited);
        }
        self
    }

    /// Returns the routes, and the limiters to clean up.
    ///
    /// Panics if a limit belongs to a service that was not passed to
    /// [`Self::limit`].
    pub(crate) fn finish(self) -> (Routes, MethodLimiters) {
        assert!(
            self.limits.is_empty(),
            "rate limits of unknown services: {:?}",
            self.limits
        );
        (Routes::from(self.router), MethodLimiters(self.limiters))
    }
}

/// The config of `limit`, or `None` for a limit that allows everything.
fn governor_config(limit: BurstLimit) -> Option<GovernorConfig<ClientIpExtractor, NoOpMiddleware>> {
    GovernorConfigBuilder::default()
        .period(limit.period)
        .burst_size(u32::try_from(limit.burst).unwrap_or(u32::MAX))
        .key_extractor(ClientIpExtractor)
        .finish()
}

pub(crate) struct MethodLimiters(Vec<SharedRateLimiter<IpBucket, NoOpMiddleware>>);

impl MethodLimiters {
    /// Forgets addresses that are no longer limited.
    pub(crate) fn retain_recent(&self) {
        for limiter in &self.0 {
            limiter.retain_recent();
        }
    }
}

type KeyedLimiter<K, C> =
    RateLimiter<K, DefaultKeyedStateStore<K>, C, NoOpMiddleware<<C as Clock>::Instant>>;

/// Counts failed authentications per address and method.
///
/// `governor` charges on every check, so a separate map holds the methods an
/// address is blocked from, which is checked without charging.
pub(crate) struct AuthFailureLimiter<C: Clock = DefaultClock> {
    limiter: Option<KeyedLimiter<(IpBucket, String), C>>,
    blocked: Mutex<HashMap<IpBucket, HashMap<String, C::Instant>>>,
    clock: C,
}

impl AuthFailureLimiter {
    pub(crate) fn new(limit: Option<BurstLimit>) -> Self {
        Self::with_clock(limit, DefaultClock::default())
    }
}

impl<C: Clock + Clone> AuthFailureLimiter<C> {
    fn with_clock(limit: Option<BurstLimit>, clock: C) -> Self {
        let limiter = limit
            .and_then(quota)
            .map(|quota| RateLimiter::dashmap_with_clock(quota, clock.clone()));
        Self {
            limiter,
            blocked: Mutex::default(),
            clock,
        }
    }

    /// Rejects a request of `method` from `ip` if the address is blocked from
    /// it.
    ///
    /// Fails with `ResourceExhausted` and a `retry-after` in seconds, which
    /// clients back off on.
    fn check(&self, method: &str, ip: &ClientIp) -> Result<(), Status> {
        let now = self.clock.now();
        let blocked_until = self
            .blocked
            .lock()
            .expect("poisoned")
            .get(&ip.bucket())
            .and_then(|methods| methods.get(method))
            .copied();
        match blocked_until {
            Some(until) if until > now => Err(rejected(method, until.duration_since(now).into())),
            _ => Ok(()),
        }
    }

    /// Charges a failed authentication of `method` from `ip`.
    ///
    /// Blocks the method for the address once its allowance is used up.
    fn record(&self, method: &str, ip: &ClientIp) {
        let Some(limiter) = &self.limiter else {
            return;
        };
        let bucket = ip.bucket();
        if let Err(not_until) = limiter.check_key(&(bucket, method.to_owned())) {
            self.blocked
                .lock()
                .expect("poisoned")
                .entry(bucket)
                .or_default()
                .insert(method.to_owned(), not_until.earliest_possible());
        }
    }

    /// Forgets addresses that are no longer limited.
    pub(crate) fn retain_recent(&self) {
        if let Some(limiter) = &self.limiter {
            limiter.retain_recent();
        }
        let now = self.clock.now();
        self.blocked.lock().expect("poisoned").retain(|_, methods| {
            methods.retain(|_, until| *until > now);
            !methods.is_empty()
        });
    }
}

/// The quota of `limit`, or `None` for a limit that allows everything.
fn quota(limit: BurstLimit) -> Option<Quota> {
    let burst = NonZeroU32::new(u32::try_from(limit.burst).unwrap_or(u32::MAX))?;
    Some(Quota::with_period(limit.period)?.allow_burst(burst))
}

fn rejected(method: &str, wait: Duration) -> Status {
    counter!(METRIC_REJECTED, "grpc_method" => method.to_owned()).increment(1);
    let mut status = Status::resource_exhausted("Too many failed authentications");
    let retry_after = u64::try_from(wait.as_millis().div_ceil(1000).max(1)).unwrap_or(u64::MAX);
    status
        .metadata_mut()
        .insert("retry-after", MetadataValue::from(retry_after));
    status
}

/// The method of a gRPC path, e.g. `RegisterUser` of
/// `/auth_service.v1.AuthService/RegisterUser`.
fn grpc_method(path: &str) -> &str {
    path.rsplit_once('/').map_or(path, |(_, method)| method)
}

/// Applies an [`AuthFailureLimiter`] to requests that carry a [`ClientIp`].
#[derive(Clone)]
pub(crate) struct AuthFailureLayer {
    limiter: Arc<AuthFailureLimiter>,
}

impl AuthFailureLayer {
    pub(crate) fn new(limiter: Arc<AuthFailureLimiter>) -> Self {
        Self { limiter }
    }
}

impl<S> Layer<S> for AuthFailureLayer {
    type Service = AuthFailureService<S>;

    fn layer(&self, inner: S) -> Self::Service {
        AuthFailureService {
            inner,
            limiter: self.limiter.clone(),
        }
    }
}

#[derive(Clone)]
pub(crate) struct AuthFailureService<S, C: Clock = DefaultClock> {
    inner: S,
    limiter: Arc<AuthFailureLimiter<C>>,
}

impl<S, C, B, ResBody> Service<Request<B>> for AuthFailureService<S, C>
where
    S: Service<Request<B>, Response = Response<ResBody>>,
    C: Clock + Clone,
    ResBody: Default,
{
    type Response = Response<ResBody>;
    type Error = S::Error;
    type Future = AuthFailureFuture<S::Future, ResBody, C>;

    fn poll_ready(&mut self, cx: &mut Context<'_>) -> Poll<Result<(), Self::Error>> {
        self.inner.poll_ready(cx)
    }

    fn call(&mut self, request: Request<B>) -> Self::Future {
        // The connect info interceptor sets the address of every request.
        let Some(ip) = request.extensions().get::<ClientIp>().copied() else {
            return AuthFailureFuture::Inner {
                future: self.inner.call(request),
                record: None,
            };
        };
        let method = grpc_method(request.uri().path()).to_owned();
        if let Err(status) = self.limiter.check(&method, &ip) {
            return AuthFailureFuture::Rejected {
                response: Some(status.into_http()),
            };
        }
        AuthFailureFuture::Inner {
            future: self.inner.call(request),
            record: Some(AuthFailureRecord {
                limiter: self.limiter.clone(),
                ip,
                method,
            }),
        }
    }
}

/// What to charge if the request fails to authenticate.
pub(crate) struct AuthFailureRecord<C: Clock> {
    limiter: Arc<AuthFailureLimiter<C>>,
    ip: ClientIp,
    method: String,
}

#[pin_project(project = AuthFailureFutureProj)]
pub(crate) enum AuthFailureFuture<F, B, C: Clock> {
    Rejected {
        response: Option<Response<B>>,
    },
    Inner {
        #[pin]
        future: F,
        record: Option<AuthFailureRecord<C>>,
    },
}

impl<F, B, E, C> Future for AuthFailureFuture<F, B, C>
where
    F: Future<Output = Result<Response<B>, E>>,
    C: Clock + Clone,
{
    type Output = Result<Response<B>, E>;

    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        match self.project() {
            AuthFailureFutureProj::Rejected { response } => {
                Poll::Ready(Ok(response.take().expect("polled after completion")))
            }
            AuthFailureFutureProj::Inner { future, record } => {
                let result = ready!(future.poll(cx));
                // tonic puts the status of a failed call into the extensions
                if let Ok(response) = &result
                    && response
                        .extensions()
                        .get::<Status>()
                        .is_some_and(is_auth_failure)
                    && let Some(AuthFailureRecord {
                        limiter,
                        ip,
                        method,
                    }) = record.take()
                {
                    limiter.record(&method, &ip);
                }
                Poll::Ready(result)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::net::{IpAddr, Ipv4Addr};

    use airbackend::rate_limiter::auth_failure;
    use governor::clock::FakeRelativeClock;
    use tonic::Code;
    use tower::service_fn;

    use super::*;

    fn ip(last: u8) -> ClientIp {
        ClientIp::new(IpAddr::V4(Ipv4Addr::new(203, 0, 113, last)))
    }

    fn limit(burst: u64, period: Duration) -> BurstLimit {
        BurstLimit { burst, period }
    }

    fn request(path: &str, ip: ClientIp) -> Request<Body> {
        let mut request = Request::builder().uri(path).body(Body::empty()).unwrap();
        request.extensions_mut().insert(ip);
        request
    }

    fn grpc_code<B>(response: &Response<B>) -> Code {
        Code::from_bytes(response.headers().get("grpc-status").unwrap().as_bytes())
    }

    #[test]
    fn blocks_a_method_after_failed_authentications() {
        let clock = FakeRelativeClock::default();
        let limiter =
            AuthFailureLimiter::with_clock(Some(limit(2, Duration::from_secs(10))), clock.clone());
        for _ in 0..2 {
            limiter.record("SendMessage", &ip(1));
            limiter.check("SendMessage", &ip(1)).unwrap();
        }
        limiter.record("SendMessage", &ip(1));
        let status = limiter.check("SendMessage", &ip(1)).unwrap_err();
        assert_eq!(status.code(), Code::ResourceExhausted);
        assert_eq!(status.metadata().get("retry-after").unwrap(), "10");

        // Only this method from this address
        limiter.check("Listen", &ip(1)).unwrap();
        limiter.check("SendMessage", &ip(2)).unwrap();

        clock.advance(Duration::from_secs(10));
        limiter.check("SendMessage", &ip(1)).unwrap();
        limiter.retain_recent();
        assert!(limiter.blocked.lock().unwrap().is_empty());
    }

    #[test]
    fn without_a_limit_nothing_is_blocked() {
        let limiter = AuthFailureLimiter::with_clock(None, FakeRelativeClock::default());
        for _ in 0..100 {
            limiter.record("SendMessage", &ip(1));
        }
        limiter.check("SendMessage", &ip(1)).unwrap();
    }

    #[tokio::test]
    async fn service_charges_marked_auth_failures_only() {
        let limiter = Arc::new(AuthFailureLimiter::with_clock(
            Some(limit(2, Duration::from_secs(10))),
            FakeRelativeClock::default(),
        ));
        let inner = service_fn(|request: Request<Body>| async move {
            let status = if request.uri().path().ends_with("/Listen") {
                auth_failure(Status::not_found("unknown client"))
            } else {
                Status::not_found("unknown group")
            };
            Ok::<_, Infallible>(status.into_http::<Body>())
        });
        let mut service = AuthFailureService { inner, limiter };

        let listen = "/queue_service.v1.QueueService/Listen";
        let resync = "/delivery_service.v1.DeliveryService/Resync";
        let mut call = async |path: &str| {
            let ready = service.ready().await.unwrap();
            grpc_code(&ready.call(request(path, ip(1))).await.unwrap())
        };
        for _ in 0..3 {
            assert_eq!(call(listen).await, Code::NotFound);
            assert_eq!(call(resync).await, Code::NotFound);
        }
        assert_eq!(call(listen).await, Code::ResourceExhausted);
        assert_eq!(call(resync).await, Code::NotFound);
    }

    /// A gRPC service that answers every call with `Ok`.
    #[derive(Clone)]
    struct OkService;

    impl NamedService for OkService {
        const NAME: &'static str = "test.v1.TestService";
    }

    impl Service<Request<Body>> for OkService {
        type Response = Response<Body>;
        type Error = Infallible;
        type Future = std::future::Ready<Result<Response<Body>, Infallible>>;

        fn poll_ready(&mut self, _: &mut Context<'_>) -> Poll<Result<(), Infallible>> {
            Poll::Ready(Ok(()))
        }

        fn call(&mut self, _: Request<Body>) -> Self::Future {
            std::future::ready(Ok(Status::ok("").into_http()))
        }
    }

    fn register_limit(service: &'static str) -> Vec<IpMethodLimit> {
        vec![IpMethodLimit {
            service,
            method: "Register",
            limit: limit(2, Duration::from_secs(60)),
        }]
    }

    #[tokio::test]
    async fn routes_limited_methods_through_their_limiter() {
        let (routes, _limiters) =
            MethodLimitRoutes::new(Routes::new(OkService), register_limit(OkService::NAME))
                .limit(OkService)
                .finish();
        let router = routes.prepare().into_axum_router();
        let call = async |path: &str, ip: ClientIp| {
            let request = request(path, ip).map(axum::body::Body::new);
            router.clone().oneshot(request).await.unwrap()
        };

        let register = "/test.v1.TestService/Register";
        let other = "/test.v1.TestService/Other";
        for _ in 0..2 {
            assert_eq!(grpc_code(&call(register, ip(1)).await), Code::Ok);
        }
        let response = call(register, ip(1)).await;
        assert_eq!(grpc_code(&response), Code::ResourceExhausted);
        assert!(response.headers().contains_key("retry-after"));

        // Other addresses and methods are not affected
        assert_eq!(grpc_code(&call(register, ip(2)).await), Code::Ok);
        for _ in 0..10 {
            assert_eq!(grpc_code(&call(other, ip(1)).await), Code::Ok);
        }
    }

    #[test]
    #[should_panic(expected = "rate limits of unknown services")]
    fn limits_of_unrouted_services_panic() {
        let _ = MethodLimitRoutes::new(Routes::new(OkService), register_limit("unknown.v1.Other"))
            .limit(OkService)
            .finish();
    }
}
