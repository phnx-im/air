// SPDX-FileCopyrightText: 2023 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

use std::{
    collections::BTreeMap,
    net::SocketAddr,
    sync::{Arc, Mutex},
    time::Duration,
};

pub mod controlled_listener;
pub mod core_user_ext;
pub mod setup;

use airbackend::{
    air_service::{BackendService, MaxDevices},
    auth_service::{
        AuthService,
        admission::{ChallengeSendError, ChallengeSender},
    },
    ds::{Ds, storage::Storage},
    qs::{PushNotificationError, PushNotificationProvider, Qs},
    relay_service::{RelayLimits, Rs},
    settings::{
        BurstLimit, BurstLimitOverride, DatabaseSettings, IdentityRateLimitsSettings,
        IpRateLimitsSettings, RateLimitsSettings, RegistrationPolicy,
    },
};
use aircommon::{
    identifiers::Fqdn,
    messages::push_token::{PushToken, PushTokenOperator},
};
use airserver::{
    Addressed as _, ServerRunParams, as_connector::SimpleAsConnector,
    configurations::get_configuration_from_str, network_provider::MockNetworkProvider,
    qs_connector::SimpleEnqueueProvider, run,
};
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sqlx::{AssertSqlSafe, Connection, PgConnection};
use tokio::{
    runtime::Handle,
    task::{JoinHandle, block_in_place},
};
use tokio_util::sync::CancellationToken;
use tonic::Status;
use tracing::info;
use uuid::Uuid;

use crate::{
    init_test_tracing,
    utils::{
        controlled_listener::{ControlHandle, ControlledIncoming, Mode},
        setup::TestBackendParams,
    },
};

const BASE_CONFIG: &str = include_str!("../../../server/configuration/base.yaml");
const LOCAL_CONFIG: &str = include_str!("../../../server/configuration/local.yaml");

const TEST_RATE_LIMITS: RateLimitsSettings = RateLimitsSettings {
    period: Duration::from_millis(1),
    burst: 1000,
    ip: NO_IP_RATE_LIMITS,
    identity: NO_IDENTITY_RATE_LIMITS,
};

/// Loose enough that no test hits the identity limits by accident.
pub const NO_IDENTITY_RATE_LIMITS: IdentityRateLimitsSettings = IdentityRateLimitsSettings {
    default: BurstLimit {
        burst: 1_000_000,
        period: Duration::from_micros(1),
    },
    methods: BTreeMap::new(),
};

pub const NO_IP_RATE_LIMITS: IpRateLimitsSettings = IpRateLimitsSettings {
    default: BurstLimitOverride {
        burst: Some(1_000_000),
        period: Some(Duration::from_micros(1)),
    },
    methods: BTreeMap::new(),
};

/// What the server tried to send to a push endpoint. The tests read the
/// challenge here instead of from a push service.
pub type SentChallenges = Arc<Mutex<Vec<String>>>;

#[derive(Debug)]
struct LoopbackChallengeSender {
    sent: SentChallenges,
}

#[async_trait]
impl ChallengeSender for LoopbackChallengeSender {
    fn supports(&self, _operator: &PushTokenOperator) -> bool {
        true
    }

    async fn send_challenge(
        &self,
        _push_token: &PushToken,
        _session_id: Uuid,
        challenge: &str,
        _expires_at: DateTime<Utc>,
    ) -> Result<(), ChallengeSendError> {
        self.sent
            .lock()
            .expect("the challenge lock is poisoned")
            .push(challenge.to_owned());
        Ok(())
    }
}

/// The push tokens the QS sent a push to, in the order it sent them.
///
/// The tests read them here instead of from APNs or FCM.
pub type SentPushes = Arc<Mutex<Vec<String>>>;

#[derive(Debug, Clone)]
struct RecordingPushNotificationProvider {
    sent: SentPushes,
}

impl PushNotificationProvider for RecordingPushNotificationProvider {
    async fn push(&self, push_token: PushToken) -> Result<(), PushNotificationError> {
        self.sent
            .lock()
            .expect("the push lock is poisoned")
            .push(push_token.token().to_owned());
        Ok(())
    }
}

pub struct SpawnedApp {
    pub address: SocketAddr,
    pub control_handle: ControlHandle,
    pub codes: Vec<String>,
    pub sent_challenges: SentChallenges,
    pub sent_pushes: SentPushes,
    pub max_devices: [MaxDevices; 3],
    db_settings: DatabaseSettings,
    db_name: Uuid,
    stop: CancellationToken,
    server_handle: Option<JoinHandle<()>>,
}

impl SpawnedApp {
    pub(crate) fn qs_database_url(&self) -> String {
        let mut db_settings = self.db_settings.clone();
        db_settings.name = self.db_name.to_string();
        db_settings.connection_string()
    }

    /// Has the AS sign a credential for `user_id` with a fresh key, outside
    /// any RPC.
    pub(crate) async fn mint_user_credential(
        &self,
        user_id: &aircommon::identifiers::UserId,
    ) -> (
        aircommon::credentials::UserCredential,
        aircommon::credentials::keys::UserSigningKey,
    ) {
        use aircommon::{
            credentials::{UserCredentialCsr, keys::UserSigningKey},
            crypto::signatures::DEFAULT_SIGNATURE_SCHEME,
        };
        let mut db_settings = self.db_settings.clone();
        db_settings.name = self.db_name.to_string();
        let mut connection = PgConnection::connect(&db_settings.connection_string())
            .await
            .unwrap();
        let (csr, prelim_key) =
            UserCredentialCsr::new(user_id.clone(), DEFAULT_SIGNATURE_SCHEME).unwrap();
        let credential = AuthService::sign_user_credential_csr(&mut connection, csr).await;
        connection.close().await.unwrap();
        let signing_key = UserSigningKey::from_prelim_key(prelim_key, credential.clone()).unwrap();
        (credential, signing_key)
    }

    async fn cleanup(&mut self) {
        let db_name = self.db_name;
        execute_without_database(&self.db_settings, format!(r#"DROP DATABASE "{db_name}""#)).await;
        info!(%db_name, "Dropped test database");
    }
}

async fn execute_without_database(db_settings: &DatabaseSettings, statement: String) {
    let mut connection = PgConnection::connect(&db_settings.connection_string_without_database())
        .await
        .unwrap();
    sqlx::query(AssertSqlSafe(statement))
        .execute(&mut connection)
        .await
        .unwrap();
}

impl Drop for SpawnedApp {
    fn drop(&mut self) {
        self.stop.cancel();
        if let Some(handle) = self.server_handle.take() {
            block_in_place(|| {
                Handle::current().block_on(async move {
                    handle.await.expect("Server stopped with an error");
                    self.cleanup().await;
                });
            });
        }
        info!("Test server stopped");
    }
}

pub(crate) async fn spawn_app(
    domain: Fqdn,
    network_provider: MockNetworkProvider,
    params: TestBackendParams,
) -> SpawnedApp {
    init_test_tracing();

    let TestBackendParams {
        rate_limits,
        relay,
        version_policy,
        registration,
        unredeemable_code,
        max_attachment_size,
        upload_quota,
        max_devices,
        ds: ds_settings,
    } = params;

    // Load configuration
    let configuration = get_configuration_from_str(BASE_CONFIG, LOCAL_CONFIG)
        .expect("Could not load configuration.");

    // Port binding
    let mut listen = configuration.application.listen;
    listen.set_port(0); // Bind to a random port

    // Controlled listener
    let (listener, control_handle) = ControlledIncoming::bind(listen)
        .await
        .expect("Failed to bind controlled listener.");

    let interceptor_control_handle = control_handle.clone();

    let fault_hook = move |path: &str| {
        match interceptor_control_handle.mode() {
            Mode::DropNextResponse if interceptor_control_handle.take_armed(path) => {
                interceptor_control_handle.set_drop_connection_on_write()
            }
            Mode::DropNextRequest if interceptor_control_handle.take_armed(path) => {
                interceptor_control_handle.fired();
                return Err(Status::unavailable("cancelled for interop test"));
            }
            Mode::RejectNextRequest if interceptor_control_handle.take_armed(path) => {
                interceptor_control_handle.fired();
                return Err(Status::invalid_argument("rejected for interop test"));
            }
            Mode::FailNextRequest if interceptor_control_handle.take_armed(path) => {
                interceptor_control_handle.fired();
                return Err(Status::internal("failed for interop test"));
            }
            Mode::ExpireNextRequest if interceptor_control_handle.take_armed(path) => {
                interceptor_control_handle.fired();
                return Err(Status::deadline_exceeded("expired for interop test"));
            }
            _ => {}
        }
        Ok(())
    };

    let address = listener.local_addr().unwrap();

    let db_name = Uuid::new_v4();

    let stop = CancellationToken::new();

    let max_devices = max_devices.unwrap_or(configuration.application.max_devices);

    // The services share a single schema and use disjoint tables, so they also
    // share a single database. It is created upfront, because concurrent
    // services would all try to create it.
    execute_without_database(
        &configuration.database,
        format!(r#"CREATE DATABASE "{db_name}""#),
    )
    .await;
    let db_settings = DatabaseSettings {
        name: db_name.to_string(),
        ..configuration.database.clone()
    };
    let (mut ds, mut auth_service, qs) = tokio::try_join!(
        Ds::new(
            &db_settings,
            domain.clone(),
            version_policy.clone(),
            max_devices,
            stop.clone(),
        ),
        AuthService::new(
            &db_settings,
            domain.clone(),
            version_policy.clone(),
            max_devices,
            stop.clone(),
        ),
        Qs::new(
            &db_settings,
            domain.clone(),
            version_policy.clone(),
            max_devices,
            stop.clone(),
        ),
    )
    .expect("Failed to connect to database.");

    let mut storage_config = configuration
        .storage
        .clone()
        .expect("no storage configuration");
    storage_config.max_attachment_size = max_attachment_size;
    storage_config.upload_quota = upload_quota;
    ds.set_storage(Storage::new(storage_config));
    ds.set_settings(ds_settings);
    ds.set_create_step_fault_hook(fault_hook.clone());

    let as_connector = SimpleAsConnector::new(&auth_service);

    // Any policy that can close the gate needs codes to answer it with.
    let codes = if registration.policy == RegistrationPolicy::Open {
        Vec::new()
    } else {
        const N: usize = 10;
        auth_service.invitation_codes_generate(N).await.unwrap();
        let redeemed = false;
        auth_service
            .invitation_codes_list(N, redeemed)
            .await
            .unwrap()
            .map(|(code, _)| code)
            .collect::<Vec<_>>()
    };
    auth_service.set_registration_settings(registration);
    let sent_challenges = SentChallenges::default();
    auth_service.set_challenge_sender(Arc::new(LoopbackChallengeSender {
        sent: sent_challenges.clone(),
    }));
    if let Some(code) = unredeemable_code {
        auth_service.set_unredeemable_code(code);
    }

    let max_devices = [
        ds.max_devices_handle(),
        auth_service.max_devices_handle(),
        qs.max_devices_handle(),
    ];

    let sent_pushes = SentPushes::default();
    let push_notification_provider = RecordingPushNotificationProvider {
        sent: sent_pushes.clone(),
    };

    let qs_connector = SimpleEnqueueProvider {
        qs: qs.clone(),
        push_notification_provider,
        network: network_provider.clone(),
    };

    let relay_limits = RelayLimits::new(&qs, &relay, stop.clone())
        .await
        .expect("Failed to set up the relay's rate limits.");
    let rs = Rs::new(stop.clone(), relay);

    // Start the server
    let server = run(
        ServerRunParams {
            listener,
            metrics_listener: None,
            ds,
            auth_service,
            as_connector,
            qs,
            qs_connector,
            rs,
            relay_limits,
            rate_limits: rate_limits.unwrap_or(TEST_RATE_LIMITS),
            shutdown: stop.clone(),
        },
        fault_hook,
    )
    .await;

    // Execute the server in the background
    let server_handle = tokio::spawn(async move {
        server.await.expect("Server stopped with an error");
    });

    // Return the address
    SpawnedApp {
        address,
        control_handle,
        codes,
        sent_challenges,
        sent_pushes,
        max_devices,
        db_settings: configuration.database,
        db_name,
        stop,
        server_handle: Some(server_handle),
    }
}
