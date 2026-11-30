// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

use std::pin::Pin;

use aircommon::crypto::signatures::{keys::QsUserVerifyingKey, signable::Verifiable};
use airprotos::{
    relay_service::{
        mdl::{MDL_RELAYED_VERSIONS, MdlMessage, ProvisionRequest, SessionAssigned},
        v1::{
            LinkClientRequest, LinkClientRequestPayload, RelayFrame, RendezVousId,
            relay_service_server::RelayService,
        },
    },
    signed::SignedRequest,
    validation::MissingFieldExt,
};
use futures_util::Stream;
use tokio::{
    sync::{mpsc, oneshot},
    time::timeout_at,
};
use tokio_stream::{StreamExt, wrappers::ReceiverStream};
use tonic::{Request, Response, Status, Streaming, async_trait};
use tracing::{error, info, warn};
use uuid::Uuid;

use crate::{
    client_ip::{ClientIp, IpBucket},
    qs::QsConnector,
    relay_service::{RelayLimits, Rs, sessions::Outbound},
};

/// Frames a peer may fall behind by before its sender blocks. The protocol
/// is a ping-pong, so anything beyond a couple of frames is slack.
const CHANNEL_CAPACITY: usize = 8;

pub struct GrpcRs<Qep: QsConnector> {
    rs: Rs,
    limits: RelayLimits,
    qs_connector: Qep,
}

impl<Qep: QsConnector> GrpcRs<Qep> {
    pub fn new(rs: Rs, limits: RelayLimits, qs_connector: Qep) -> Self {
        Self {
            rs,
            limits,
            qs_connector,
        }
    }
}

/// The address bucket a request counts under.
fn ip_bucket<T>(request: &Request<T>) -> Result<IpBucket, Status> {
    request
        .extensions()
        .get::<ClientIp>()
        .map(ClientIp::bucket)
        .ok_or_else(|| {
            error!("no client address on a relay request");
            Status::internal("failed to resolve the client address")
        })
}

fn too_many_requests() -> Status {
    Status::resource_exhausted("Too many requests, please try again later")
}

/// Pipes one peer's inbound frames to the other peer.
async fn forward(id: &RendezVousId, mut inbound: Streaming<RelayFrame>, peer: Outbound) {
    while let Some(frame) = inbound.next().await {
        match frame {
            Ok(frame) => {
                if peer.send(Ok(frame)).await.is_err() {
                    break;
                }
            }
            Err(status) => {
                warn!(rendezvous_id = %id, %status, "inbound stream failed");
                break;
            }
        }
    }
    info!(rendezvous_id = %id, "peer disconnected");
}

/// Pipes the provisioner's frames to the responder once one attaches.
async fn relay_provisioner(
    id: &RendezVousId,
    mut inbound: Streaming<RelayFrame>,
    responder_ready_rx: oneshot::Receiver<Outbound>,
) {
    let buffered = match inbound.next().await {
        Some(Ok(frame)) => frame,
        Some(Err(status)) => {
            warn!(rendezvous_id = %id, %status, "provisioner stream failed");
            return;
        }
        None => return,
    };

    // The provisioner sends nothing more until a responder attaches, so the
    // stream ending or carrying another frame means the session is over. A
    // closed stream must end the session right away, or its code stays
    // claimable after the new device moved on.
    let responder = tokio::select! {
        responder = responder_ready_rx => match responder {
            Ok(responder) => responder,
            Err(_) => return,
        },
        frame = inbound.next() => {
            if let Some(Ok(_)) = frame {
                warn!(rendezvous_id = %id, "provisioner sent a frame before the responder attached");
            }
            return;
        }
    };

    if responder.send(Ok(buffered)).await.is_ok() {
        forward(id, inbound, responder).await;
    }
}

#[async_trait]
impl<Qep: QsConnector> RelayService for GrpcRs<Qep> {
    type MultiDeviceProvisionClientStream =
        Pin<Box<dyn Stream<Item = Result<RelayFrame, Status>> + Send>>;

    async fn multi_device_provision_client(
        &self,
        request: Request<Streaming<RelayFrame>>,
    ) -> Result<Response<Self::MultiDeviceProvisionClientStream>, Status> {
        if !self.limits.allow_provision(ip_bucket(&request)?).await {
            return Err(too_many_requests());
        }
        let mut inbound = request.into_inner();

        let frame = inbound.message().await?.ok_or_else(|| {
            Status::invalid_argument("stream closed before the provisioning request")
        })?;
        let message = MdlMessage::from_frame(&frame).map_err(|error| {
            warn!(%error, "malformed linking frame");
            Status::invalid_argument("malformed linking message")
        })?;
        let MdlMessage::ProvisionRequest(ProvisionRequest { version }) = message else {
            return Err(Status::invalid_argument("expected a provisioning request"));
        };
        if !MDL_RELAYED_VERSIONS.contains(&version) {
            return Err(Status::failed_precondition(
                "unsupported linking protocol version",
            ));
        }

        let (outbound_tx, outbound_rx) = mpsc::channel(CHANNEL_CAPACITY);
        let (session, responder_ready_rx, cancel) = self
            .rs
            .open(outbound_tx.clone())
            .ok_or_else(|| Status::resource_exhausted("no rendezvous id available"))?;

        let assigned = MdlMessage::SessionAssigned(SessionAssigned {
            rendezvous_id: session.id().value.clone(),
        })
        .into_frame()
        .map_err(|error| {
            error!(%error, "failed to encode the session assignment");
            Status::internal("encoding failure")
        })?;
        outbound_tx
            .try_send(Ok(assigned))
            .expect("a fresh channel whose receiver is held here has room");

        // The guard's drop ends the session, so hitting the deadline tears
        // down both peers' forwarding tasks.
        let expires_at = session.expires_at();
        tokio::spawn(cancel.run_until_cancelled_owned(async move {
            let relay = relay_provisioner(session.id(), inbound, responder_ready_rx);
            if timeout_at(expires_at, relay).await.is_err() {
                warn!(rendezvous_id = %session.id(), "linking session expired");
            }
        }));

        Ok(Response::new(
            Box::pin(ReceiverStream::new(outbound_rx)) as Self::MultiDeviceProvisionClientStream
        ))
    }

    type MultiDeviceLinkClientStream =
        Pin<Box<dyn Stream<Item = Result<RelayFrame, Status>> + Send>>;

    async fn multi_device_link_client(
        &self,
        request: Request<Streaming<RelayFrame>>,
    ) -> Result<Response<Self::MultiDeviceLinkClientStream>, Status> {
        if !self.limits.allow_link_from(ip_bucket(&request)?).await {
            return Err(too_many_requests());
        }
        let mut inbound = request.into_inner();

        // The first frame is the signed request, so only a registered user
        // can consume a session's single authentication attempt.
        let first_frame = inbound
            .message()
            .await?
            .ok_or_else(|| Status::invalid_argument("stream closed before LinkClientRequest"))?;

        let request: SignedRequest<LinkClientRequest> = prost::Message::decode(first_frame.payload)
            .map_err(|error| {
                error!(%error, "failed to decode initial msg");
                Status::internal("decoding failure")
            })?;

        let qs_user_id: Uuid = request
            .inner()
            .payload
            .as_ref()
            .ok_or_missing_field("payload")?
            .sender
            .ok_or_missing_field("sender")?
            .value
            .ok_or_missing_field("uuid value")?
            .into();
        let qs_user_id = aircommon::identifiers::QsUserId::from(qs_user_id);

        let qs_user_signature_key: QsUserVerifyingKey = self
            .qs_connector
            .user_verifying_key(qs_user_id)
            .await
            .map_err(|error| {
                error!(%error, "failed to load QS user signing key");
                Status::internal("internal error")
            })?
            .ok_or_else(|| Status::not_found("user not found"))?;

        let payload: LinkClientRequestPayload = request
            .verify(&qs_user_signature_key)
            .map_err(|_| Status::invalid_argument("invalid signature"))?;

        // Charged only now that the sender proved it owns the account, and
        // before the lookup, so attempts at sessions that do not exist count.
        if !self.limits.allow_link_by(qs_user_id).await {
            return Err(too_many_requests());
        }

        let rendezvous_id = payload.rendezvous_id.ok_or_missing_field("rendezvous_id")?;
        let Ok(id) = RendezVousId::new(rendezvous_id.value) else {
            return Err(Status::not_found("session not found"));
        };

        let (outbound_tx, outbound_rx) = mpsc::channel(CHANNEL_CAPACITY);
        let Some((provisioner, cancel, session)) = self.rs.claim(&id, outbound_tx) else {
            return Err(Status::not_found("session not found"));
        };
        info!(rendezvous_id = %id, "attached the responder to a linking session");

        tokio::spawn(cancel.run_until_cancelled_owned(async move {
            forward(session.id(), inbound, provisioner).await;
        }));

        Ok(Response::new(
            Box::pin(ReceiverStream::new(outbound_rx)) as Self::MultiDeviceLinkClientStream
        ))
    }
}
