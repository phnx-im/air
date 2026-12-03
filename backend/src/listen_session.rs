// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

use std::{pin::pin, time::Duration};

use futures_util::{Stream, stream::BoxStream};
use tokio::{
    sync::mpsc::error::TrySendError,
    time::{Instant, sleep_until},
};
use tokio_stream::{StreamExt, wrappers::ReceiverStream};
use tokio_util::sync::CancellationToken;
use tonic::Status;
use tracing::{Instrument, error};

use crate::util::StatusExt;

/// Handles the requests of a listen session.
pub(crate) trait ListenRequestHandler<Req, Resp>: Send + 'static {
    /// Processes a single request.
    ///
    /// Returning an error ends the session. The error is sent to the client as the terminal status
    /// of the response stream.
    fn handle(&mut self, request: Req) -> impl Future<Output = Result<(), Status>> + Send;

    /// Interval after which a keep-alive is sent when nothing else was sent.
    fn server_keep_alive_interval(&self) -> Option<Duration> {
        None
    }

    /// The keep-alive to send, see [`Self::server_keep_alive_interval`].
    fn server_keep_alive(&self) -> Option<Resp> {
        None
    }
}

enum Event<Req, Resp> {
    Incoming(Req),
    Deliver(Resp),
    ServerKeepAlive,
    Evicted,
    Aborted,
}

/// Spawns a task driving a listen session over a bidirectional gRPC stream and returns its response
/// stream.
///
/// Requests are handled by `handler`, `responses` are delivered to the client as is. Both are
/// processed sequentially in a single task, biased towards requests, so that already received
/// requests are handled before shutdown or eviction ends the session.
///
/// The session ends when:
///
/// - The client half-closes the stream: all requests received before are handled, then the response
///   stream is closed with OK. Observing OK on the client means that everything sent was processed.
/// - The transport fails or the client resets the stream: the session ends abruptly, in-flight
///   requests are unconfirmed.
/// - `responses` ends: the client is told via an ABORTED status. The caller must ensure that
///   `responses` only ends when this session is superseded (evicted).
/// - `stop` is cancelled: the client is told an UNAVAILABLE status.
/// - `handler` fails: its error is terminal status.
///
/// If `handler` has a keep-alive interval, a keep-alive is sent whenever nothing was sent for that
/// long. A keep-alive is skipped if the response buffer is full, since the client then receives
/// data anyway.
///
/// `name` identifies the session in logs. `handler` is dropped when the session ends.
pub(crate) fn spawn_listen_session<Req, Resp>(
    requests: impl Stream<Item = Result<Req, Status>> + Send + 'static,
    responses: impl Stream<Item = Resp> + Send + 'static,
    stop: CancellationToken,
    mut handler: impl ListenRequestHandler<Req, Resp>,
    name: &'static str,
) -> BoxStream<'static, Result<Resp, Status>>
where
    Req: Send + 'static,
    Resp: Send + 'static,
{
    const OUT_CHANNEL_BUFFER_SIZE: usize = 16; // not too big for applying backpressure
    let (out_tx, out_rx) = tokio::sync::mpsc::channel(OUT_CHANNEL_BUFFER_SIZE);

    let session = async move {
        let mut requests = pin!(requests);
        let mut responses = pin!(responses);

        let server_keep_alive_interval = handler.server_keep_alive_interval();
        let mut server_keep_alive_at =
            server_keep_alive_interval.map(|interval| Instant::now() + interval);

        // Process incoming requests and responses to deliver sequentially
        loop {
            let event = tokio::select! {
                biased;
                req = requests.next() => {
                    match req {
                        // The client sent a request
                        Some(Ok(req)) => Event::Incoming(req),
                        // The transport failed or the client reset the stream. Ending abruptly,
                        // in-flight acks are lost and the corresponding messages will be
                        // redelivered.
                        Some(Err(status)) => {
                            if !status.is_client_disconnect() {
                                error!(%status, %name, "listen request stream failed");
                            }
                            let _ = out_tx.send(Err(status)).await;
                            return;
                        }
                        // The client half-closed the request stream. All requests sent before are
                        // processed at this point. Returning drops out_tx which closes the response
                        // with OK trailers. This is the client's confirmation that its requests are
                        // durable.
                        None => return,
                    }
                }
                // The server is shutting down
                _ = stop.cancelled() => Event::Aborted,
                resp = responses.next() => match resp {
                    // A response to deliver to the client
                    Some(resp) => Event::Deliver(resp),
                    // The stream ended (e.g. evicted by a newer listener).
                    None => Event::Evicted,
                },
                _ = async { sleep_until(server_keep_alive_at.unwrap()).await }, if server_keep_alive_at.is_some() => {
                    Event::ServerKeepAlive
                }
            };

            match event {
                Event::Incoming(request) => {
                    if let Err(error) = handler.handle(request).await {
                        // We report the error to the client and stop.
                        error!(%error, %name, "error processing listen request");
                        let _ = out_tx.send(Err(error)).await;
                        return;
                    }
                    // Nothing was sent
                    continue;
                }
                Event::Deliver(response) => {
                    if out_tx.send(Ok(response)).await.is_err() {
                        return;
                    }
                }
                Event::ServerKeepAlive => {
                    if let Some(server_keep_alive) = handler.server_keep_alive() {
                        match out_tx.try_send(Ok(server_keep_alive)) {
                            Ok(()) | Err(TrySendError::Full(_)) => {}
                            Err(TrySendError::Closed(_)) => return,
                        }
                    }
                }
                Event::Evicted => {
                    let _ = out_tx.send(Err(Status::aborted("evicted"))).await;
                    return;
                }
                Event::Aborted => {
                    let _ = out_tx
                        .send(Err(Status::unavailable("server stopped")))
                        .await;
                    return;
                }
            }
            // Something was sent
            server_keep_alive_at =
                server_keep_alive_interval.map(|interval| Instant::now() + interval);
        }
    };
    tokio::spawn(session.in_current_span());

    Box::pin(ReceiverStream::new(out_rx))
}

#[cfg(test)]
mod tests {
    use tokio::sync::mpsc;
    use tokio_stream::wrappers::ReceiverStream;

    use super::*;

    const INTERVAL: Duration = Duration::from_secs(60);

    struct Handler {
        interval: Option<Duration>,
    }

    impl ListenRequestHandler<u64, &'static str> for Handler {
        async fn handle(&mut self, _request: u64) -> Result<(), Status> {
            Ok(())
        }

        fn server_keep_alive_interval(&self) -> Option<Duration> {
            self.interval
        }

        fn server_keep_alive(&self) -> Option<&'static str> {
            Some("server_keep_alive")
        }
    }

    struct Session {
        /// Kept open, dropping it ends the session
        _requests: mpsc::Sender<Result<u64, Status>>,
        responses: mpsc::Sender<&'static str>,
        out: BoxStream<'static, Result<&'static str, Status>>,
        start: Instant,
    }

    impl Session {
        fn spawn(interval: Option<Duration>) -> Self {
            let (requests, requests_rx) = mpsc::channel(16);
            let (responses, responses_rx) = mpsc::channel(32);
            let out = spawn_listen_session(
                ReceiverStream::new(requests_rx),
                ReceiverStream::new(responses_rx),
                CancellationToken::new(),
                Handler { interval },
                "test",
            );
            Self {
                _requests: requests,
                responses,
                out,
                start: Instant::now(),
            }
        }

        /// The next response and when it arrived
        async fn next(&mut self) -> (&'static str, Duration) {
            let response = self.out.next().await.unwrap().unwrap();
            (response, self.start.elapsed())
        }
    }

    #[tokio::test(start_paused = true)]
    async fn server_keep_alive_after_idle_interval() {
        let mut session = Session::spawn(Some(INTERVAL));
        assert_eq!(session.next().await, ("server_keep_alive", INTERVAL));
        assert_eq!(session.next().await, ("server_keep_alive", 2 * INTERVAL));
    }

    #[tokio::test(start_paused = true)]
    async fn delivery_resets_keep_alive() {
        let mut session = Session::spawn(Some(INTERVAL));
        tokio::time::sleep(Duration::from_secs(30)).await;
        session.responses.send("message").await.unwrap();
        let delivered_at = Duration::from_secs(30);
        assert_eq!(session.next().await, ("message", delivered_at));
        assert_eq!(
            session.next().await,
            ("server_keep_alive", delivered_at + INTERVAL)
        );
    }

    #[tokio::test(start_paused = true)]
    async fn no_keep_alive_without_interval() {
        let mut session = Session::spawn(None);
        tokio::time::sleep(10 * INTERVAL).await;
        session.responses.send("message").await.unwrap();
        assert_eq!(session.next().await, ("message", 10 * INTERVAL));
    }

    #[tokio::test(start_paused = true)]
    async fn no_keep_alive_when_buffer_full() {
        let mut session = Session::spawn(Some(INTERVAL));
        // Fills the response buffer of the session
        for _ in 0..16 {
            session.responses.send("message").await.unwrap();
        }
        tokio::time::sleep(INTERVAL + Duration::from_secs(1)).await;
        for _ in 0..16 {
            assert_eq!(session.next().await.0, "message");
        }
        // The skipped keep-alive is not sent late, the next one comes after the next interval
        assert_eq!(session.next().await, ("server_keep_alive", 2 * INTERVAL));
    }
}
