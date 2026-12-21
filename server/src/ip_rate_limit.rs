// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Rate limits per gRPC method and client address.

use std::{convert::Infallible, time::Duration};

use airbackend::{
    client_ip::IpBucket,
    settings::{BurstLimit, IpRateLimitsSettings},
};
use governor::middleware::NoOpMiddleware;
use tonic::{
    body::Body,
    codegen::http::{Request, Response},
    server::NamedService,
    service::Routes,
};
use tower::{Layer, Service, ServiceExt};
use tower_governor::{
    GovernorLayer,
    governor::{GovernorConfig, GovernorConfigBuilder, SharedRateLimiter},
};
use tracing::info;

use crate::connect_info::ClientIpExtractor;

/// Methods that answer whether a username exists without authenticating.
const LIMITED_METHODS: &[&str] = &["CheckUsernameExists", "ConnectUsername"];

pub(crate) type IpRateLimiter = SharedRateLimiter<IpBucket, NoOpMiddleware>;

pub(crate) fn governor_config(
    period: Duration,
    burst: u32,
) -> GovernorConfig<ClientIpExtractor, NoOpMiddleware> {
    GovernorConfigBuilder::default()
        .period(period)
        .burst_size(burst)
        .key_extractor(ClientIpExtractor)
        .finish()
        .expect("invalid governor config")
}

/// Routes each limited method of `svc` through a limiter of its own, which
/// takes precedence over the route of `svc` in `routes`.
pub(crate) fn limit_methods<S>(
    routes: Routes,
    svc: S,
    limits: &IpRateLimitsSettings,
) -> (Routes, Vec<IpRateLimiter>)
where
    S: Service<Request<Body>, Response = Response<Body>, Error = Infallible>
        + NamedService
        + Clone
        + Send
        + Sync
        + 'static,
    S::Future: Send + 'static,
{
    let mut router = routes.into_axum_router();
    let mut limiters = Vec::new();
    for method in LIMITED_METHODS {
        let BurstLimit { burst, period } = limits.limit(method);
        info!(method, burst, ?period, "Applying rate limit per IP");
        let config = governor_config(period, u32::try_from(burst).unwrap_or(u32::MAX));
        limiters.push(config.limiter().clone());
        let limited = GovernorLayer::new(config)
            .layer(svc.clone())
            .map_request(|request: Request<axum::body::Body>| request.map(Body::new));
        router = router.route_service(&format!("/{}/{method}", S::NAME), limited);
    }
    (Routes::from(router), limiters)
}
