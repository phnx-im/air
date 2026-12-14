// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Multi-device linking

use std::sync::Mutex;

use aircommon::identifiers::Fqdn;
use aircoreclient::clients::{
    CoreUser,
    multi_device::{MultiDeviceLinkClientError, MultiDeviceProvisionStep},
};
use airprotos::client::self_group::LinkedDevicePlatform;
use anyhow::{Context, Result};
use flutter_rust_bridge::frb;
use qrcode::QrCode;
use tokio::sync::oneshot;
use tokio_util::sync::CancellationToken;
use tracing::{debug, error};
use url::Url;

use crate::{
    StreamSink,
    api::{user::User, user_cubit::UserCubitBase},
};

const LINKING_URL_SCHEME: &str = "air";
const LINKING_URL_PATH: &str = "multiDeviceLinkingCode";
const LINKING_URL_CODE: &str = "code";

/// Builds the QR-code URL that a fresh device displays for an existing device
/// to scan.
fn multi_device_linking_url(domain: &Fqdn, code: &str) -> String {
    format!("{LINKING_URL_SCHEME}://{domain}/{LINKING_URL_PATH}?{LINKING_URL_CODE}={code}")
}

/// Extracts the linking code from a QR payload produced by
/// [`multi_device_linking_url`].
pub(crate) fn linking_code_from_url(fqdn: &Fqdn, url: &str) -> Option<String> {
    let url = Url::parse(url).ok()?;
    if url.scheme() != LINKING_URL_SCHEME {
        debug!(%url, "wrong scheme, skipping URL");
        return None;
    }

    if !url.host().is_some_and(|host| fqdn.is_host(host.to_owned())) {
        debug!(%url, "wrong host, skipping URL");
        return None;
    }

    if url.path().trim_start_matches('/') != LINKING_URL_PATH {
        debug!(%url, "wrong path, skipping URL");
        return None;
    }

    let code = url
        .query_pairs()
        .find_map(|(key, value)| (key == LINKING_URL_CODE).then(|| value.into_owned()))?;
    if code.is_empty() {
        debug!(%url, "empty linking code, skipping URL");
        None
    } else {
        Some(code)
    }
}

/// An event emitted while a fresh device provisions itself against an existing account.
pub enum MultiDeviceProvisionEvent {
    /// The relay confirmed a linking code.
    Code {
        qrcode_svg: Option<String>,
        code: String,
    },
    /// The existing device has established the session and the linking process is ongoing.
    Linking,
    /// The existing device connected and linking completed successfully. The
    /// bootstrapped user can be claimed via [`MultiDeviceProvisionedUser::take`].
    Linked,
    /// The session ended without linking.
    Failed(String),
    /// The device limit was reached.
    DeviceLimitReached { max_devices: u32 },
}

/// Enables Dart to claim the bootstrapped user once linking succeeds.
#[frb(opaque)]
pub struct MultiDeviceProvisionedUser {
    user: Mutex<Option<User>>,
    cancel: CancellationToken,
}

impl MultiDeviceProvisionedUser {
    #[frb(sync)]
    pub fn new() -> Self {
        Self {
            user: Mutex::new(None),
            cancel: CancellationToken::new(),
        }
    }

    #[frb(sync)]
    pub fn take(&self) -> Option<User> {
        self.user.lock().unwrap().take()
    }

    /// Aborts a running provisioning session and discards its local database.
    ///
    /// Has no effect once linking has finished.
    #[frb(sync)]
    pub fn cancel(&self) {
        self.cancel.cancel();
    }
}

/// Runs a multi-device provisioning session on a fresh device.
///
/// `db_path` is where the freshly linked client's databases are created.
pub async fn multi_device_provision_client(
    domain: String,
    db_path: String,
    provisioned_user: &MultiDeviceProvisionedUser,
    sink: StreamSink<MultiDeviceProvisionEvent>,
) -> Result<()> {
    let domain: Fqdn = domain.parse()?;
    let (session_tx, mut session_rx) = tokio::sync::mpsc::channel::<MultiDeviceProvisionStep>(1);

    let qrcode_domain = domain.clone();
    let forward_code = async {
        while let Some(msg) = session_rx.recv().await {
            match msg {
                MultiDeviceProvisionStep::Code(code) => {
                    let qrcode_svg = QrCode::new(multi_device_linking_url(&qrcode_domain, &code))
                        .map(|code| {
                            use qrcode::render::svg;
                            code.render::<svg::Color>()
                                .min_dimensions(200, 200)
                                .dark_color(svg::Color("#000000"))
                                .light_color(svg::Color("#FFFFFF"))
                                .quiet_zone(false)
                                .build()
                        })
                        .ok();

                    if let Err(error) =
                        sink.add(MultiDeviceProvisionEvent::Code { code, qrcode_svg })
                    {
                        error!(%error, "failed to forward MultiDeviceProvisionEvent to the Dart side");
                    }
                }
                MultiDeviceProvisionStep::Linking => {
                    if let Err(error) = sink.add(MultiDeviceProvisionEvent::Linking) {
                        error!(%error, "failed to forward MultiDeviceProvisionEvent to the Dart side");
                    }
                }
            }
        }
    };

    let linking_session = async {
        let event = match CoreUser::new_linked(
            &db_path,
            domain,
            None,
            session_tx,
            provisioned_user.cancel.clone(),
        )
        .await
        {
            Ok(core_user) => {
                let user = User::with_db_path(core_user, &db_path).await;
                *provisioned_user.user.lock().unwrap() = Some(user);
                MultiDeviceProvisionEvent::Linked
            }
            Err(error) => {
                error!(%error, "multi-device provisioning failed");
                MultiDeviceProvisionEvent::Failed(error.to_string())
            }
        };
        if let Err(error) = sink.add(event) {
            error!(%error, "failed to forward MultiDeviceProvisionEvent to the Dart side");
        }
    };

    tokio::join!(forward_code, linking_session);

    Ok(())
}

/// Lets Dart approve a pending multi-device link.
#[frb(opaque)]
pub struct MultiDeviceLinkConfirmation {
    tx: Mutex<Option<oneshot::Sender<String>>>,
    rx: Mutex<Option<oneshot::Receiver<String>>>,
}

impl MultiDeviceLinkConfirmation {
    #[frb(sync)]
    pub fn new() -> Self {
        let (tx, rx) = oneshot::channel();
        Self {
            tx: Mutex::new(Some(tx)),
            rx: Mutex::new(Some(rx)),
        }
    }

    /// Approves the link, unblocking the linking task.
    ///
    /// `device_name` is the name to give the newly linked device. An empty name
    /// leaves the new device's own default in place.
    #[frb(sync)]
    pub fn confirm(&self, device_name: String) {
        if let Some(tx) = self.tx.lock().unwrap().take() {
            let _ = tx.send(device_name);
        }
    }

    /// Takes the receiver to hand to the linking task.
    #[frb(ignore)]
    fn take_receiver(&self) -> Option<oneshot::Receiver<String>> {
        self.rx.lock().unwrap().take()
    }
}

/// An event emitted while the acceptor (existing device) links a fresh device.
pub enum MultiDeviceLinkEvent {
    /// Connected to the relay; waiting for the user to approve on this device via
    /// [`MultiDeviceLinkConfirmation::confirm`].
    AwaitingConfirmation {
        /// The name of the new device's platform, to prefill the device name.
        suggested_name: Option<String>,
    },
    /// Linking completed successfully.
    Linked,
    /// Linking failed (e.g. the connection dropped or the session expired).
    Failed(String),
    SessionNotFound,
    /// Device limit reached
    DeviceLimitReached {
        max_devices: u32,
    },
}

/// Drives the acceptor (existing-device) side of multi-device linking.
pub async fn multi_device_link_client(
    user_cubit: &UserCubitBase,
    code: String,
    confirmation: &MultiDeviceLinkConfirmation,
    sink: StreamSink<MultiDeviceLinkEvent>,
) -> Result<()> {
    let confirmation_rx = confirmation
        .take_receiver()
        .context("multi-device link confirmation already used")?;
    let (connected_tx, connected_rx) = oneshot::channel::<Option<LinkedDevicePlatform>>();

    let forward_connected = async {
        if let Ok(platform) = connected_rx.await
            && let Err(error) = sink.add(MultiDeviceLinkEvent::AwaitingConfirmation {
                suggested_name: platform.map(|platform| platform.label().to_owned()),
            })
        {
            error!(%error, "failed to forward MultiDeviceLinkEvent to the Dart side");
        }
    };

    let linking = async {
        let event = match Box::pin(user_cubit.core_user().multi_device_link_client(
            code,
            connected_tx,
            confirmation_rx,
        ))
        .await
        {
            Ok(Ok(())) => MultiDeviceLinkEvent::Linked,
            Ok(Err(
                MultiDeviceLinkClientError::SessionNotFound
                | MultiDeviceLinkClientError::InvalidCode,
            )) => MultiDeviceLinkEvent::SessionNotFound,
            Ok(Err(MultiDeviceLinkClientError::DeviceLimitReached { max_devices })) => {
                MultiDeviceLinkEvent::DeviceLimitReached { max_devices }
            }
            Err(error) => {
                error!(%error, "multi-device linking failed");
                MultiDeviceLinkEvent::Failed(error.to_string())
            }
        };

        if let Err(error) = sink.add(event) {
            error!(%error, "failed to forward MultiDeviceLinkEvent to the Dart side");
        }
    };

    tokio::join!(forward_connected, linking);

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const CODE: &str = "482915637204";

    fn fqdn() -> Fqdn {
        "air.ms".parse().unwrap()
    }

    #[test]
    fn reads_linking_url() {
        let url = multi_device_linking_url(&fqdn(), CODE);
        assert_eq!(linking_code_from_url(&fqdn(), &url).as_deref(), Some(CODE));
    }

    #[test]
    fn rejects_other_payloads() {
        let cases = [
            (
                "another domain",
                multi_device_linking_url(&"example.com".parse().unwrap(), CODE),
            ),
            ("not a URL", "hello world".to_owned()),
            (
                "wrong scheme",
                format!("https://air.ms/multiDeviceLinkingCode?code={CODE}"),
            ),
            (
                "wrong path",
                format!("air://air.ms/linkingCode?code={CODE}"),
            ),
            ("no code", "air://air.ms/multiDeviceLinkingCode".to_owned()),
            (
                "empty code",
                "air://air.ms/multiDeviceLinkingCode?code=".to_owned(),
            ),
        ];
        for (name, url) in cases {
            assert_eq!(linking_code_from_url(&fqdn(), &url), None, "{name}");
        }
    }
}
