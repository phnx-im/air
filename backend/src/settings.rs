// SPDX-FileCopyrightText: 2024 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

use std::{
    collections::BTreeMap,
    net::{IpAddr, Ipv4Addr, SocketAddr},
    path::PathBuf,
};

use aircommon::{DEFAULT_MAX_ATTACHMENT_SIZE, registration::ChallengeKind};
use airprotos::{
    auth_service::v1::auth_service_server, delivery_service::v1::delivery_service_server,
    queue_service::v1::queue_service_server,
};
use chrono::{DateTime, Duration, Utc};
use semver::Version;
use serde::Deserialize;
use zeroize::Zeroize;

/// Configuration for the server.
#[derive(Deserialize, Clone, Debug)]
pub struct Settings {
    pub database: DatabaseSettings,
    pub application: ApplicationSettings,
    /// If this isn't present, the provider will not send push notifications to
    /// apple devices.
    pub apns: Option<ApnsSettings>,
    /// If this isn't present, the provider will not send push notifications to
    /// android devices.
    pub fcm: Option<FcmSettings>,
    /// If this isn't present, the support for attachments is disabled.
    pub storage: Option<StorageSettings>,
    #[serde(default)]
    pub ratelimits: RateLimitsSettings,
    #[serde(default)]
    pub registration: RegistrationSettings,
    #[serde(default)]
    pub relay: RelaySettings,
    #[serde(default)]
    pub ds: DsSettings,
}

/// Configuration for the application.
#[derive(Deserialize, Clone, Debug)]
pub struct ApplicationSettings {
    /// The address to listen for incoming requests
    #[serde(default = "default_listen")]
    pub listen: SocketAddr,
    /// The address to serve metrics on
    ///
    /// Note: This is not the same address as the address for the incoming request, because the
    /// metrics *must not* be exposed to the outside world.
    #[serde(default = "default_listen_metrics")]
    pub listen_metrics: SocketAddr,
    /// The domain of the users on this server
    ///
    /// Users on this server will have ids of the form `<id>@<domain>`.
    ///
    /// Can *not* be changed after the first start of the server.
    pub domain: String,
    /// List of version expirations
    ///
    /// 1. Version older than some entry -> the earliest matching expires_on governs: past means
    ///    blocked, future means allowed-with-warning.
    /// 2. Otherwise -> allowed, unconditionally. This includes versions newer than any entry.
    #[serde(default)]
    pub version_expirations: Vec<VersionExpiration>,
    /// Special invitation code that is never redeemed.
    ///
    /// This code can be used to register as many users as desired. Useful for testing.
    pub unredeemablecode: Option<String>,
    /// Maximum number of devices that can be linked to this user.
    ///
    /// 0 means no limit.
    #[serde(default = "default_max_devices")]
    pub max_devices: u32,
}

/// A version expiration entry
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
pub struct VersionExpiration {
    /// The version that is no longer allowed.
    pub older_than: Version,
    /// When any version < `older_than` is not allowed anymore.
    ///
    /// Accepts a date `YYYY-MM-DD` (midnight UTC) or an RFC 3339 timestamp.
    #[serde(with = "date_or_datetime")]
    pub expires_on: DateTime<Utc>,
}

fn default_listen() -> SocketAddr {
    SocketAddr::new(IpAddr::V4(Ipv4Addr::new(127, 0, 0, 1)), 8080)
}

fn default_listen_metrics() -> SocketAddr {
    SocketAddr::new(IpAddr::V4(Ipv4Addr::new(127, 0, 0, 1)), 9090)
}

fn default_max_devices() -> u32 {
    10
}

/// Configuration for the database.
#[derive(Deserialize, Clone, Debug)]
pub struct DatabaseSettings {
    pub username: String,
    pub password: String,
    pub port: u16,
    pub host: String,
    pub name: String,
    pub cacertpath: Option<String>,
}

#[derive(Debug, Deserialize, Clone)]
pub struct FcmSettings {
    // The path to the service account key file.
    pub path: PathBuf,
}

#[derive(Debug, Deserialize, Clone)]
pub struct ApnsSettings {
    pub keyid: String,
    pub teamid: String,
    pub privatekeypath: PathBuf,
    /// The app's bundle id.
    pub topic: Option<String>,
    /// Production or sandbox.
    pub endpoint: Option<String>,
}

/// Settings for an external object storage provider
#[derive(Debug, Deserialize, Clone)]
pub struct StorageSettings {
    /// Endpoint for the storage provider
    pub endpoint: String,
    /// Region for the storage provider
    pub region: String,
    /// Access key ID for the storage provider
    pub access_key_id: String,
    /// Secret access key for the storage provider
    pub secret_access_key: SecretAccessKey,
    /// Bucket name for the storage provider
    #[serde(default = "default_bucket")]
    pub bucket: String,
    #[serde(default = "default_debug_logs_bucket")]
    pub debug_logs_bucket: String,
    /// Force path style for the storage provider
    #[serde(default)]
    pub force_path_style: bool,
    /// Expiration for signed upload URLs
    ///
    /// Default is 5 minutes.
    #[serde(default = "default_5min", with = "duration_seconds")]
    pub upload_expiration: Duration,
    /// Expiration for signed download URLs
    ///
    /// Default is 5 minutes.
    #[serde(default = "default_5min", with = "duration_seconds")]
    pub download_expiration: Duration,
    /// Expiration for signed debug logs download URLs
    ///
    /// Default is the maximum allowed time by the AWS API (1 week).
    #[serde(default = "default_1week", with = "duration_seconds")]
    pub download_debug_logs_expiration: Duration,
    /// Maximum size of an encrypted attachment in bytes
    ///
    /// Default fits an attachment of 20 MB.
    #[serde(default = "default_max_attachment_size")]
    pub max_attachment_size: u64,
    /// Path prefixes in the bucket for different storage object types
    #[serde(default)]
    pub storage_paths: StoragePaths,
    /// Bytes a user may provision for attachments and profiles at once, which
    /// become available again over the window. No quota when absent.
    #[serde(default)]
    pub upload_quota: Option<WindowLimit>,
    /// Bytes a user may provision for debug logs at once, which become
    /// available again over the window. No quota when absent.
    #[serde(default)]
    pub debug_logs_upload_quota: Option<WindowLimit>,
}

#[derive(Debug, Deserialize, Clone, Zeroize)]
pub struct SecretAccessKey(String);

impl AsRef<str> for SecretAccessKey {
    fn as_ref(&self) -> &str {
        &self.0
    }
}

impl From<SecretAccessKey> for String {
    fn from(secret_access_key: SecretAccessKey) -> Self {
        secret_access_key.0
    }
}

impl From<String> for SecretAccessKey {
    fn from(secret_access_key: String) -> Self {
        Self(secret_access_key)
    }
}

impl DatabaseSettings {
    /// Add the TLS mode to the connection string if the CA certificate path is
    /// set.
    fn add_tls_mode(&self, mut connection_string: String) -> String {
        if let Some(ref ca_cert_path) = self.cacertpath {
            connection_string.push_str(&format!("?sslmode=verify-ca&sslrootcert={ca_cert_path}"));
        } else {
            tracing::warn!(
                "No CA certificate path set for database connection. TLS will not be enabled."
            );
        }
        connection_string
    }

    /// Compose the base connection string without the database name.
    fn base_connection_string(&self) -> String {
        format!(
            "postgres://{}:{}@{}:{}",
            self.username, self.password, self.host, self.port
        )
    }

    /// Get the connection string for the database.
    pub fn connection_string(&self) -> String {
        let mut connection_string = self.base_connection_string();
        connection_string.push('/');
        connection_string.push_str(&self.name);
        self.add_tls_mode(connection_string)
    }

    /// Get the connection string for the database without the database name.
    /// Enables TLS by default.
    pub fn connection_string_without_database(&self) -> String {
        let connection_string = self.base_connection_string();
        self.add_tls_mode(connection_string)
    }
}

/// Limits on requests, by client address and by authenticated identity.
#[derive(Debug, Deserialize, Clone, Default)]
pub struct RateLimitsSettings {
    /// Applies per client address to requests that do not authenticate as an
    /// identity, and to failed authentications.
    #[serde(default)]
    pub ip: IpRateLimitsSettings,
    /// Applies per gRPC method and identity a request is authenticated as,
    /// after its signature is verified.
    #[serde(default)]
    pub identity: IdentityRateLimitsSettings,
}

/// Limits per gRPC method and client address.
///
/// Only methods that do not authenticate as an identity have a limit, so
/// clients behind a shared address do not share one for their own requests.
/// `authfailures` limits requests that fail to authenticate, per method.
///
/// E.g. `AIR_RATELIMITS_IP_METHODS_REGISTERUSER_BURST=50` overrides the burst
/// of `RegisterUser`. A field left out falls back to the built-in limit.
/// Methods without a built-in limit cannot be limited.
#[derive(Debug, Deserialize, Clone)]
pub struct IpRateLimitsSettings {
    #[serde(default = "default_true")]
    pub enabled: bool,
    /// Overrides by gRPC method name, case-insensitive.
    #[serde(default)]
    pub methods: BTreeMap<String, BurstLimitOverride>,
    #[serde(default)]
    pub authfailures: BurstLimitOverride,
}

/// The limit of a gRPC method per client address.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IpMethodLimit {
    /// The fully qualified gRPC service name.
    pub service: &'static str,
    pub method: &'static str,
    pub limit: BurstLimit,
}

impl IpRateLimitsSettings {
    pub const DEFAULT: Self = Self {
        enabled: true,
        methods: BTreeMap::new(),
        authfailures: BurstLimitOverride {
            burst: None,
            period: None,
        },
    };

    /// No limits per client address.
    pub const DISABLED: Self = Self {
        enabled: false,
        methods: BTreeMap::new(),
        authfailures: BurstLimitOverride {
            burst: None,
            period: None,
        },
    };

    /// All methods with a limit, with their overrides applied.
    pub fn method_limits(&self) -> Vec<IpMethodLimit> {
        if !self.enabled {
            return Vec::new();
        }
        DEFAULT_IP_LIMITS
            .iter()
            .map(|&(service, method, limit)| {
                let limit = self
                    .methods
                    .iter()
                    .find(|(name, _)| name.eq_ignore_ascii_case(method))
                    .map_or(limit, |(_, configured)| configured.or(limit));
                IpMethodLimit {
                    service,
                    method,
                    limit,
                }
            })
            .collect()
    }

    /// Configured method names without a built-in limit, which are ignored.
    pub fn unknown_methods(&self) -> impl Iterator<Item = &str> {
        self.methods.keys().map(String::as_str).filter(|name| {
            !DEFAULT_IP_LIMITS
                .iter()
                .any(|(_, method, _)| method.eq_ignore_ascii_case(name))
        })
    }

    /// The limit of failed authentications per method, if enabled.
    pub fn auth_failure_limit(&self) -> Option<BurstLimit> {
        self.enabled
            .then(|| self.authfailures.or(DEFAULT_AUTH_FAILURE_LIMIT))
    }
}

impl Default for IpRateLimitsSettings {
    fn default() -> Self {
        Self::DEFAULT
    }
}

const fn burst_limit(burst: u64, period_millis: u64) -> BurstLimit {
    BurstLimit {
        burst,
        period: std::time::Duration::from_millis(period_millis),
    }
}

const AS: &str = auth_service_server::SERVICE_NAME;
const QS: &str = queue_service_server::SERVICE_NAME;
const DS: &str = delivery_service_server::SERVICE_NAME;

/// Limits per client address of the methods that do not authenticate as an
/// identity.
///
/// Registration fits a group signing up together. Group key RPCs fit a newly
/// linked device catching up on all its groups.
const DEFAULT_IP_LIMITS: &[(&str, &str, BurstLimit)] = &[
    (AS, "RegisterUser", burst_limit(20, 180_000)),
    (AS, "CreateAdmissionSession", burst_limit(20, 180_000)),
    (AS, "CheckInvitationCode", burst_limit(10, 60_000)),
    (AS, "GetInvitationCodes", burst_limit(10, 60_000)),
    (AS, "CreateUsername", burst_limit(20, 60_000)),
    (AS, "CheckUsernameExists", burst_limit(30, 10_000)),
    (AS, "ConnectUsername", burst_limit(30, 10_000)),
    (AS, "GetRegistrationInfo", burst_limit(100, 1_000)),
    (AS, "AsCredentials", burst_limit(100, 1_000)),
    (AS, "GetUserProfile", burst_limit(500, 100)),
    (QS, "CreateUser", burst_limit(20, 180_000)),
    (QS, "QsEncryptionKey", burst_limit(100, 1_000)),
    (QS, "KeyPackage", burst_limit(500, 100)),
    (QS, "ApqKeyPackage", burst_limit(500, 100)),
    (DS, "WelcomeInfo", burst_limit(500, 100)),
    (DS, "ExternalCommitInfo", burst_limit(500, 100)),
    (DS, "EpochSnapshot", burst_limit(500, 100)),
    (DS, "ConnectionGroupInfo", burst_limit(500, 100)),
    (DS, "JoinConnectionGroup", burst_limit(500, 100)),
    (DS, "ApqJoinConnectionGroup", burst_limit(500, 100)),
    (DS, "CloseConnectionGroup", burst_limit(500, 100)),
    (DS, "ApqCloseConnectionGroup", burst_limit(500, 100)),
];

/// Failed authentications per client address and method.
const DEFAULT_AUTH_FAILURE_LIMIT: BurstLimit = burst_limit(50, 10_000);

/// Limits per gRPC method and authenticated identity.
///
/// An identity is an AS user or username, a QS user or client, or a member of
/// a DS group. Each limit allows bursts of up to `burst` requests and
/// replenishes one request every `period`, in milliseconds. E.g.
/// `AIR_RATELIMITS_IDENTITY_METHODS_SENDMESSAGE_BURST=50` overrides the burst
/// of `SendMessage`. A field left out falls back to the default.
#[derive(Debug, Deserialize, Clone)]
pub struct IdentityRateLimitsSettings {
    #[serde(
        default = "default_identity_limit",
        deserialize_with = "deserialize_identity_default"
    )]
    pub default: BurstLimit,
    /// Overrides by gRPC method name, case-insensitive.
    ///
    /// Case-insensitive since environment variables arrive lowercased. A name
    /// applies in every service with a method of that name.
    #[serde(default)]
    pub methods: BTreeMap<String, BurstLimitOverride>,
}

impl IdentityRateLimitsSettings {
    const DEFAULT: Self = Self {
        default: default_identity_limit(),
        methods: BTreeMap::new(),
    };

    pub fn limit(&self, method: &str) -> BurstLimit {
        self.methods
            .iter()
            .find(|(name, _)| name.eq_ignore_ascii_case(method))
            .map_or(self.default, |(_, limit)| limit.or(self.default))
    }
}

/// A token bucket of `burst` requests that refills one request every `period`.
#[derive(Debug, Deserialize, Clone, Copy, PartialEq, Eq)]
pub struct BurstLimit {
    pub burst: u64,
    #[serde(with = "duration_millis")]
    pub period: std::time::Duration,
}

impl BurstLimit {
    /// The same limit as a bucket that drains a full burst over its window.
    pub fn window_limit(self) -> WindowLimit {
        let micros = self.period.as_micros().saturating_mul(self.burst.into());
        WindowLimit {
            limit: self.burst,
            window: Duration::microseconds(micros.try_into().unwrap_or(i64::MAX)),
        }
    }
}

/// A [`BurstLimit`] whose fields fall back to another one.
#[derive(Debug, Deserialize, Clone, Copy, Default, PartialEq, Eq)]
pub struct BurstLimitOverride {
    pub burst: Option<u64>,
    #[serde(default, deserialize_with = "duration_millis::deserialize_opt")]
    pub period: Option<std::time::Duration>,
}

impl BurstLimitOverride {
    pub fn or(self, fallback: BurstLimit) -> BurstLimit {
        BurstLimit {
            burst: self.burst.unwrap_or(fallback.burst),
            period: self.period.unwrap_or(fallback.period),
        }
    }
}

fn deserialize_identity_default<'de, D>(d: D) -> Result<BurstLimit, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let limit = BurstLimitOverride::deserialize(d)?;
    Ok(limit.or(default_identity_limit()))
}

impl Default for IdentityRateLimitsSettings {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// Lifetime and reuse policy of a device-linking rendezvous session.
///
/// Field names carry no underscores, because environment overrides split on
/// them (`AIR_RELAY_SESSIONTTL`).
#[derive(Debug, Deserialize, Clone)]
pub struct RelaySettings {
    /// How long a session lives after its rendezvous ID is assigned.
    #[serde(with = "duration_millis", default = "default_session_ttl")]
    pub sessionttl: std::time::Duration,
    /// How long an ended session's rendezvous ID is held back from reuse, so
    /// that a code typed just after it expired does not reach an unrelated
    /// fresh session.
    #[serde(with = "duration_millis", default = "default_id_quarantine")]
    pub idquarantine: std::time::Duration,
    /// Sessions one client address may open, and link attempts it may make,
    /// per hour.
    #[serde(default = "default_relay_attempts")]
    pub perip: u64,
    /// Link attempts one registered user may make per hour. Every attempt
    /// with a valid signature counts, whether or not its session exists, so
    /// this caps how many codes one account can guess.
    #[serde(default = "default_relay_attempts")]
    pub peruser: u64,
}

impl Default for RelaySettings {
    fn default() -> Self {
        Self {
            sessionttl: default_session_ttl(),
            idquarantine: default_id_quarantine(),
            perip: default_relay_attempts(),
            peruser: default_relay_attempts(),
        }
    }
}

/// Bounds of the delivery service.
///
/// Environment variables cannot override these fields, because environment
/// overrides split on the underscores in their names.
#[derive(Debug, Deserialize, Clone)]
pub struct DsSettings {
    /// How long a group creation stream may take from its prepare step to its
    /// create step.
    #[serde(default = "default_5min", with = "duration_seconds")]
    pub create_deadline: Duration,
    /// Open group creation streams one user may have at a time.
    #[serde(default = "default_create_streams_per_user")]
    pub create_streams_per_user: usize,
    /// Authenticated group creation streams this process accepts at a time.
    #[serde(default = "default_create_streams")]
    pub create_streams: usize,
}

impl Default for DsSettings {
    fn default() -> Self {
        Self {
            create_deadline: default_5min(),
            create_streams_per_user: default_create_streams_per_user(),
            create_streams: default_create_streams(),
        }
    }
}

fn default_session_ttl() -> std::time::Duration {
    std::time::Duration::from_secs(10 * 60)
}

fn default_id_quarantine() -> std::time::Duration {
    std::time::Duration::from_secs(60)
}

fn default_relay_attempts() -> u64 {
    10
}

fn default_create_streams_per_user() -> usize {
    4
}

fn default_create_streams() -> usize {
    10_000
}

/// How registration is gated.
///
/// Field names carry no underscores, because environment overrides split on
/// them (`AIR_REGISTRATION_POLICY`).
#[derive(Debug, Deserialize, Clone)]
pub struct RegistrationSettings {
    #[serde(default)]
    pub policy: RegistrationPolicy,
    /// Challenge types a gated registration may answer with, in the order the
    /// server verifies them.
    #[serde(default = "default_challenges")]
    pub challenges: Vec<ChallengeKind>,
    /// Attempts at registration one client address bucket may make before the
    /// gate closes for it. Any window closes the gate, and an empty list never
    /// does.
    #[serde(default = "default_perip_thresholds")]
    pub perip: Vec<WindowLimit>,
    /// Challenge-free registrations the deployment may complete before the gate
    /// closes for everyone. Any window closes the gate, and an empty list never
    /// does.
    #[serde(default = "default_total_thresholds")]
    pub total: Vec<WindowLimit>,
    /// Terms of the push-admission challenge, which is only offered while
    /// `admissionsession` is among the challenges.
    #[serde(default)]
    pub admission: AdmissionSettings,
}

impl Default for RegistrationSettings {
    fn default() -> Self {
        Self {
            policy: RegistrationPolicy::default(),
            challenges: default_challenges(),
            perip: default_perip_thresholds(),
            total: default_total_thresholds(),
            admission: AdmissionSettings::default(),
        }
    }
}

impl RegistrationSettings {
    pub fn offers_admission_sessions(&self) -> bool {
        self.challenges.contains(&ChallengeKind::AdmissionSession)
    }
}

/// Terms of the push-admission challenge.
#[derive(Debug, Deserialize, Clone)]
pub struct AdmissionSettings {
    /// How long a session stays open for its challenge to arrive and be spent.
    #[serde(default = "default_session_lifetime", with = "duration_seconds")]
    pub sessionlifetime: Duration,
    /// Challenges one endpoint may have sent to it.
    #[serde(default = "default_send_throttle")]
    pub sendthrottle: WindowLimit,
    /// Registrations one endpoint admits. Every window applies.
    #[serde(default = "default_endpoint_quotas")]
    pub quotas: Vec<WindowLimit>,
}

impl Default for AdmissionSettings {
    fn default() -> Self {
        Self {
            sessionlifetime: default_session_lifetime(),
            sendthrottle: default_send_throttle(),
            quotas: default_endpoint_quotas(),
        }
    }
}

#[derive(Debug, Deserialize, Clone, Copy, Default, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum RegistrationPolicy {
    /// Registration never needs a challenge.
    Open,
    /// Registration needs a challenge once any threshold is reached.
    Adaptive,
    /// Registration always needs a challenge.
    #[default]
    Required,
}

/// A limit and the rolling window it applies to.
#[derive(Debug, Deserialize, Clone, Copy, PartialEq, Eq)]
pub struct WindowLimit {
    pub limit: u64,
    /// Length of the rolling window, in seconds. Required, since windows of
    /// the same limit can be orders of magnitude apart.
    #[serde(with = "duration_seconds")]
    pub window: Duration,
}

fn default_challenges() -> Vec<ChallengeKind> {
    vec![ChallengeKind::InvitationCode]
}

fn default_perip_thresholds() -> Vec<WindowLimit> {
    vec![
        WindowLimit {
            limit: 3,
            window: Duration::seconds(10),
        },
        WindowLimit {
            limit: 10,
            window: Duration::hours(1),
        },
        WindowLimit {
            limit: 20,
            window: Duration::days(1),
        },
    ]
}

fn default_total_thresholds() -> Vec<WindowLimit> {
    vec![
        WindowLimit {
            limit: 100,
            window: Duration::seconds(60),
        },
        WindowLimit {
            limit: 300,
            window: Duration::hours(1),
        },
        WindowLimit {
            limit: 1000,
            window: Duration::days(1),
        },
    ]
}

fn default_session_lifetime() -> Duration {
    Duration::minutes(5)
}

fn default_send_throttle() -> WindowLimit {
    WindowLimit {
        limit: 10,
        window: Duration::hours(1),
    }
}

/// An honest signup needs one account, so the day window is what an attacker
/// runs into and the month window caps what token rotation buys.
fn default_endpoint_quotas() -> Vec<WindowLimit> {
    vec![
        WindowLimit {
            limit: 5,
            window: Duration::days(1),
        },
        WindowLimit {
            limit: 10,
            window: Duration::days(7),
        },
    ]
}

#[derive(Debug, Deserialize, Clone)]
pub struct StoragePaths {
    /// Path prefix in the bucket for attachments
    pub attachments_path: String,
    /// Path prefix in the bucket for group profiles
    pub group_profiles_path: String,
    /// Path prefix in the bucket for user profiles
    pub user_profiles_path: String,
}

impl Default for StoragePaths {
    fn default() -> Self {
        Self {
            attachments_path: "attachments".to_owned(),
            group_profiles_path: "group-profiles".to_owned(),
            user_profiles_path: "user-profiles".to_owned(),
        }
    }
}

fn default_5min() -> Duration {
    Duration::seconds(5 * 60)
}

fn default_1week() -> Duration {
    Duration::days(7)
}

fn default_true() -> bool {
    true
}

/// A burst of 200 that refills at 4 requests per second.
const fn default_identity_limit() -> BurstLimit {
    BurstLimit {
        burst: 200,
        period: std::time::Duration::from_millis(250),
    }
}

fn default_max_attachment_size() -> u64 {
    DEFAULT_MAX_ATTACHMENT_SIZE
}

fn default_bucket() -> String {
    "data".to_string()
}

fn default_debug_logs_bucket() -> String {
    "debug-logs".to_string()
}

mod date_or_datetime {
    use chrono::{DateTime, NaiveDate, NaiveTime, Utc};
    use serde::de;

    /// Accepts a date `YYYY-MM-DD` (midnight UTC) or an RFC 3339 timestamp.
    pub fn deserialize<'de, D>(d: D) -> Result<DateTime<Utc>, D::Error>
    where
        D: de::Deserializer<'de>,
    {
        let s: String = serde::Deserialize::deserialize(d)?;
        if let Ok(date) = s.parse::<NaiveDate>() {
            return Ok(date.and_time(NaiveTime::MIN).and_utc());
        }
        DateTime::parse_from_rfc3339(&s)
            .map(|dt| dt.to_utc())
            .map_err(de::Error::custom)
    }
}

mod duration_seconds {
    use serde::de;

    use chrono::Duration;

    pub fn deserialize<'de, D>(d: D) -> Result<Duration, D::Error>
    where
        D: de::Deserializer<'de>,
    {
        let seconds: u64 = serde::Deserialize::deserialize(d)?;
        let seconds: i64 = seconds
            .try_into()
            .map_err(|_| de::Error::custom("out of range"))?;
        Ok(Duration::seconds(seconds))
    }
}

mod duration_millis {
    use serde::{Deserialize, de};

    use std::time::Duration;

    pub fn deserialize<'de, D>(d: D) -> Result<Duration, D::Error>
    where
        D: de::Deserializer<'de>,
    {
        let millis: u64 = serde::Deserialize::deserialize(d)?;
        Ok(Duration::from_millis(millis))
    }

    pub fn deserialize_opt<'de, D>(d: D) -> Result<Option<Duration>, D::Error>
    where
        D: de::Deserializer<'de>,
    {
        Ok(Option::<u64>::deserialize(d)?.map(Duration::from_millis))
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn storage_settings(extra: serde_json::Value) -> StorageSettings {
        let mut value = json!({
            "endpoint": "http://localhost:9000",
            "region": "eu-west-1",
            "access_key_id": "key",
            "secret_access_key": "secret",
        });
        value
            .as_object_mut()
            .unwrap()
            .extend(extra.as_object().unwrap().clone());
        serde_json::from_value(value).unwrap()
    }

    #[test]
    fn upload_quotas_are_absent_by_default() {
        let settings = storage_settings(json!({}));
        assert_eq!(settings.upload_quota, None);
        assert_eq!(settings.debug_logs_upload_quota, None);
    }

    #[test]
    fn upload_quotas_parse_bytes_and_window_seconds() {
        let settings = storage_settings(json!({
            "upload_quota": { "limit": 2_147_483_648_u64, "window": 604_800 },
            "debug_logs_upload_quota": { "limit": 209_715_200, "window": 86_400 },
        }));
        assert_eq!(
            settings.upload_quota,
            Some(WindowLimit {
                limit: 2_147_483_648,
                window: Duration::days(7),
            })
        );
        assert_eq!(
            settings.debug_logs_upload_quota,
            Some(WindowLimit {
                limit: 209_715_200,
                window: Duration::days(1),
            })
        );
    }

    #[test]
    fn identity_limits_override_per_method() {
        let settings: RateLimitsSettings = serde_json::from_value(json!({
            "identity": {
                "methods": { "sendmessage": { "burst": 50, "period": 100 } },
            },
        }))
        .unwrap();
        assert_eq!(
            settings.identity.limit("SendMessage"),
            BurstLimit {
                burst: 50,
                period: std::time::Duration::from_millis(100),
            }
        );
        assert_eq!(settings.identity.limit("Resync"), default_identity_limit());
    }

    #[test]
    fn identity_limits_partial_overrides_fall_back_to_default() {
        let settings: RateLimitsSettings = serde_json::from_value(json!({
            "identity": {
                "default": { "burst": 100 },
                "methods": {
                    "sendmessage": { "burst": 50 },
                    "resync": { "period": 10 },
                },
            },
        }))
        .unwrap();
        let period = default_identity_limit().period;
        assert_eq!(
            settings.identity.limit("Listen"),
            BurstLimit { burst: 100, period }
        );
        assert_eq!(
            settings.identity.limit("SendMessage"),
            BurstLimit { burst: 50, period }
        );
        assert_eq!(
            settings.identity.limit("Resync"),
            BurstLimit {
                burst: 100,
                period: std::time::Duration::from_millis(10),
            }
        );
    }

    fn ip_limit(settings: &RateLimitsSettings, method: &str) -> Option<BurstLimit> {
        settings
            .ip
            .method_limits()
            .into_iter()
            .find(|limit| limit.method == method)
            .map(|limit| limit.limit)
    }

    #[test]
    fn ip_limits_apply_to_listed_methods_only() {
        let settings = RateLimitsSettings::default();
        assert_eq!(
            ip_limit(&settings, "RegisterUser"),
            Some(burst_limit(20, 180_000))
        );
        assert_eq!(ip_limit(&settings, "SendMessage"), None);
        assert_eq!(
            settings.ip.auth_failure_limit(),
            Some(DEFAULT_AUTH_FAILURE_LIMIT)
        );
    }

    #[test]
    fn ip_limits_override_per_method() {
        let settings: RateLimitsSettings = serde_json::from_value(json!({
            "ip": {
                "methods": {
                    "registeruser": { "burst": 50 },
                    "sendmessage": { "burst": 5, "period": 1000 },
                },
                "authfailures": { "period": 1000 },
            },
        }))
        .unwrap();
        assert_eq!(
            ip_limit(&settings, "RegisterUser"),
            Some(burst_limit(50, 180_000))
        );
        assert_eq!(ip_limit(&settings, "SendMessage"), None);
        assert_eq!(
            settings.ip.unknown_methods().collect::<Vec<_>>(),
            ["sendmessage"]
        );
        assert_eq!(
            settings.ip.auth_failure_limit(),
            Some(burst_limit(DEFAULT_AUTH_FAILURE_LIMIT.burst, 1000))
        );
    }

    #[test]
    fn ip_limits_can_be_disabled() {
        let settings: RateLimitsSettings = serde_json::from_value(json!({
            "ip": { "enabled": false },
        }))
        .unwrap();
        assert!(settings.ip.method_limits().is_empty());
        assert_eq!(settings.ip.auth_failure_limit(), None);
    }

    #[test]
    fn burst_limit_drains_a_full_burst_over_its_window() {
        assert_eq!(
            default_identity_limit().window_limit(),
            WindowLimit {
                limit: 200,
                window: Duration::seconds(50),
            }
        );
    }

    #[test]
    fn version_expiration_accepts_date_and_timestamp() {
        let expiration: VersionExpiration = serde_json::from_value(json!({
            "older_than": "0.20.0",
            "expires_on": "2026-09-02",
        }))
        .unwrap();
        assert_eq!(
            expiration.expires_on,
            "2026-09-02T00:00:00Z".parse::<DateTime<Utc>>().unwrap()
        );

        let expiration: VersionExpiration = serde_json::from_value(json!({
            "older_than": "0.20.0",
            "expires_on": "2026-09-02T15:30:00Z",
        }))
        .unwrap();
        assert_eq!(
            expiration.expires_on,
            "2026-09-02T15:30:00Z".parse::<DateTime<Utc>>().unwrap()
        );

        let result = serde_json::from_value::<VersionExpiration>(json!({
            "older_than": "0.20.0",
            "expires_on": "not a date",
        }));
        assert!(result.is_err());
    }
}
