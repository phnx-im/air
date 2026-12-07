// SPDX-FileCopyrightText: 2025 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

use std::{
    sync::{Arc, atomic::Ordering},
    time::Duration,
};

use aircommon::messages::client_state::NotificationSuppression;
use aircoreclient::clients::{
    CoreUser, ListenResponse, QsListenResponder, SiblingClientStates, listen_response,
    process::{process_qs::ProcessedQsMessages, qs_stream::QsProcessEventResult},
};
use airprotos::queue_service;
use chrono::{DateTime, Utc};
use flutter_rust_bridge::frb;
use futures_util::future::Either;
use tokio::sync::watch;
use tokio_stream::{Stream, StreamExt};
use tokio_util::sync::CancellationToken;
use tonic::Code;
use tracing::{debug, error, warn};

use crate::{
    api::{notification_context::NotificationPolicy, user::User, user_cubit::VersionStatus},
    util::{BackgroundStreamContext, BackgroundStreamTask, spawn_from_sync},
};

use super::{AppState, CubitContext};

/// Keep-alive interval of the queue stream in the mobile background
const BACKGROUND_SERVER_KEEP_ALIVE: Duration = Duration::from_secs(5 * 60);

/// Whether and how to listen to the queue: `None` if not listening, otherwise
/// the keep-alive interval if any.
fn stream_mode(app_state: AppState) -> Option<Option<Duration>> {
    match app_state {
        AppState::Foreground | AppState::DesktopBackground => Some(None),
        AppState::MobileBackgroundListening => Some(Some(BACKGROUND_SERVER_KEEP_ALIVE)),
        AppState::MobileBackground => None,
    }
}

impl CubitContext {
    /// Reconnects the queue stream if it listens in the background and nothing
    /// arrived for a while.
    ///
    /// Returns whether it listens in the background.
    pub(super) fn reconnect_queue_if_silent(&self) -> bool {
        let Some(Some(server_keep_alive)) = stream_mode(*self.app_state.borrow()) else {
            return false;
        };
        let silent_for = Utc::now().timestamp() - self.queue_last_event_at.load(Ordering::Relaxed);
        // A missing keep-alive can just be late
        if silent_for >= (server_keep_alive * 5 / 2).as_secs() as i64 {
            warn!(silent_for, "no event on the queue stream, reconnecting");
            self.queue_restart.notify_waiters();
        }
        true
    }
}

#[derive(Debug)]
#[frb(ignore)]
pub(super) struct QueueContext {
    cubit_context: CubitContext,
    /// Keep-alive interval of the current stream
    server_keep_alive: Option<Duration>,
    /// Stops publishing the client state over the current stream
    stop_client_state: Option<CancellationToken>,
    /// Sibling client states received over the current stream
    sibling_client_states: Option<SiblingClientStates>,
}

/// The notifications this client suppresses because the user is looking at it.
fn suppression(app_state: AppState, policy: NotificationPolicy) -> NotificationSuppression {
    match (app_state, policy) {
        (AppState::Foreground, NotificationPolicy::SuppressChat { chat_id }) => {
            NotificationSuppression::Chat(chat_id.uuid())
        }
        (AppState::Foreground, NotificationPolicy::SuppressAll) => NotificationSuppression::All,
        _ => NotificationSuppression::None,
    }
}

/// Reports the client state to the siblings whenever the suppression changes.
///
/// The state is also reported when nothing is suppressed, so that the QS cannot
/// tell the cases apart.
async fn report_client_state_task(
    core_user: CoreUser,
    responder: QsListenResponder,
    mut app_state: watch::Receiver<AppState>,
    mut policy: watch::Receiver<NotificationPolicy>,
) {
    loop {
        // Report the current state
        let reported = suppression(*app_state.borrow_and_update(), *policy.borrow_and_update());
        match core_user.encrypt_client_state(reported) {
            Ok(encrypted) => responder.report_client_state(encrypted).await,
            Err(error) => error!(%error, "failed to encrypt client state"),
        }

        // Wait for an app state or policy change, discard
        // irrelevant updates, then go back to waiting
        loop {
            tokio::select! {
                changed = app_state.changed() => if changed.is_err() {
                    return;
                },
                changed = policy.changed() => if changed.is_err() {
                    return;
                },
            }
            // Stop waiting if the suppression changed
            if suppression(*app_state.borrow(), *policy.borrow()) != reported {
                break;
            }
        }
    }
}

impl CubitContext {
    async fn show_notifications_for_processed_qs_messages(
        &self,
        ProcessedQsMessages {
            new_chats,
            new_messages,
            errors: _,
            processed: _,
            new_connections,
            reaction_notifications,
            chats_with_changed_notifications,
            removed_chats,
        }: ProcessedQsMessages,
        siblings: Option<&SiblingClientStates>,
    ) {
        let mut notifications = Vec::with_capacity(new_chats.len() + new_messages.len());
        let user = User::from_core_user(self.core_user.clone());
        user.new_chat_notifications(&new_chats, &mut notifications)
            .await;
        let chat_notifications = user
            .message_and_reaction_notifications(
                &new_messages,
                &reaction_notifications,
                &chats_with_changed_notifications,
                siblings,
            )
            .await;
        notifications.extend(chat_notifications.additions);
        user.new_connection_request_notifications(&new_connections, &mut notifications)
            .await;
        self.show_notifications(notifications).await;

        let mut stale_chats = chat_notifications.empty_chats;
        stale_chats.extend(removed_chats);
        if !stale_chats.is_empty() {
            self.notification_service
                .cancel_chat_notifications(stale_chats)
                .await;
        }
    }
}

impl BackgroundStreamContext<ListenResponse> for QueueContext {
    async fn create_stream(
        &mut self,
    ) -> anyhow::Result<impl Stream<Item = ListenResponse> + 'static> {
        self.server_keep_alive = stream_mode(*self.cubit_context.app_state.borrow()).flatten();
        let core_user = &self.cubit_context.core_user;
        let listen = match self.server_keep_alive {
            Some(server_keep_alive) => core_user
                .listen_queue_with_server_keep_alive(server_keep_alive)
                .await
                .map(|(stream, responder)| (Either::Left(stream), responder)),
            None => core_user
                .listen_queue()
                .await
                .map(|(stream, responder)| (Either::Right(stream), responder)),
        };
        let (stream, responder) = match listen {
            Ok(stream) => {
                self.cubit_context.state_tx.send_if_modified(|state| {
                    if let VersionStatus::Supported = state.inner.version_status {
                        return false;
                    }
                    let inner = Arc::make_mut(&mut state.inner);
                    inner.version_status = VersionStatus::Supported;
                    true
                });
                stream
            }
            Err(error) if error.is_unsupported_version() => {
                self.cubit_context.state_tx.send_if_modified(|state| {
                    if let VersionStatus::Unsupported = state.inner.version_status {
                        return false;
                    }
                    let inner = Arc::make_mut(&mut state.inner);
                    inner.version_status = VersionStatus::Unsupported;
                    true
                });
                return Err(error.into());
            }
            Err(error) => {
                // An account deletion past the QS client can't listen to the
                // queue anymore, which is what starts the outbound service
                // otherwise, for example after the app was in the background.
                if let Err(error) = self.cubit_context.core_user.resume_account_deletion().await {
                    error!(%error, "failed to resume the account deletion");
                }
                return Err(error.into());
            }
        };
        self.sibling_client_states = Some(self.cubit_context.core_user.sibling_client_states()?);
        self.spawn_report_client_state(responder.clone());
        self.cubit_context
            .core_user
            .replace_qs_listen_responder(responder)
            .await;
        self.cubit_context
            .queue_last_event_at
            .store(Utc::now().timestamp(), Ordering::Relaxed);
        // The live listen treats any terminal status as stream end.
        // Reconnecting is up to the background stream task.
        Ok(stream.map_while(|result| {
            result
                .inspect_err(|error| {
                    match error.code() {
                        // Server shut down or stream was evicted
                        Code::Unavailable | Code::Aborted => {
                            warn!(%error, "qs listen stream closed");
                        }
                        _ => error!(%error, "qs listen stream closed"),
                    }
                })
                .ok()
        }))
    }

    async fn handle_event(&mut self, event: ListenResponse) -> bool {
        self.cubit_context
            .queue_last_event_at
            .store(Utc::now().timestamp(), Ordering::Relaxed);
        let event = match event {
            ListenResponse {
                event: Some(listen_response::Event::SiblingClientState(state)),
            } => {
                if let Some(states) = &mut self.sibling_client_states
                    && let Err(error) = states.try_apply(state)
                {
                    error!(%error, "failed to apply sibling client state");
                }
                return true;
            }
            event => event,
        };

        // Update the version status communicated by the server. Note that the server can also clear
        // the status.
        if let ListenResponse {
            event:
                Some(listen_response::Event::VersionStatus(queue_service::v1::VersionStatus {
                    expires_at,
                    max_devices,
                })),
        } = &event
        {
            debug!(expires_at = ?expires_at, "Received version status");
            // Whole seconds: the dismissed expiry is persisted as such and has to compare equal to
            // the announced one afterwards.
            let expires_at = expires_at.and_then(|t| DateTime::from_timestamp(t.seconds, 0));
            self.cubit_context.state_tx.send_modify(|state| {
                let inner = Arc::make_mut(&mut state.inner);
                inner.version_status = match expires_at {
                    Some(expires_at) if Utc::now() < expires_at => {
                        VersionStatus::ExpiresAt(expires_at)
                    }
                    Some(_) => VersionStatus::Unsupported,
                    None => VersionStatus::Supported,
                };
                inner.max_devices = *max_devices;
            });
        }

        let result = match self.cubit_context.core_user.process_qs_event(event).await {
            Ok(result) => result,
            Err(error) => {
                error!(%error, "Failed to process QS event");
                return false;
            }
        };

        let is_partially_processed = result.is_partially_processed();
        match result {
            QsProcessEventResult::FullyProcessed { processed }
            | QsProcessEventResult::PartiallyProcessed { processed, .. } => {
                self.cubit_context
                    .show_notifications_for_processed_qs_messages(
                        processed,
                        self.sibling_client_states.as_ref(),
                    )
                    .await;
            }
            QsProcessEventResult::Accumulated | QsProcessEventResult::Ignored => (),
        };

        // Stop stream if partially processed
        // => There is a hole in the sequence of the messages, therefore we cannot continue
        // processing them.
        !is_partially_processed
    }

    async fn on_stream_end(&mut self) {
        if let Some(stop) = self.stop_client_state.take() {
            stop.cancel();
        }
    }

    async fn in_foreground(&self) {
        let _ = self
            .cubit_context
            .app_state
            .clone()
            .wait_for(|app_state| stream_mode(*app_state).is_some())
            .await;
    }

    /// Also resolves when the stream has to reconnect in another mode or is
    /// restarted.
    async fn in_background(&self) {
        let mut app_state = self.cubit_context.app_state.clone();
        tokio::select! {
            _ = app_state.wait_for(|app_state| stream_mode(*app_state) != Some(self.server_keep_alive)) => {}
            _ = self.cubit_context.queue_restart.notified() => {}
        }
    }

    async fn retry_now(&self) {
        self.cubit_context.queue_restart.notified().await;
    }
}

impl QueueContext {
    pub(super) fn new(cubit_context: CubitContext) -> Self {
        Self {
            cubit_context,
            server_keep_alive: None,
            stop_client_state: None,
            sibling_client_states: None,
        }
    }

    fn spawn_report_client_state(&mut self, responder: QsListenResponder) {
        let stop = CancellationToken::new();
        if let Some(previous) = self.stop_client_state.replace(stop.clone()) {
            previous.cancel();
        }
        spawn_from_sync(stop.run_until_cancelled_owned(report_client_state_task(
            self.cubit_context.core_user.clone(),
            responder,
            self.cubit_context.app_state.clone(),
            self.cubit_context.notification_policy.clone(),
        )));
    }

    pub(super) fn into_task(
        self,
        cancel: CancellationToken,
    ) -> BackgroundStreamTask<Self, ListenResponse> {
        BackgroundStreamTask::new("qs", self, cancel)
    }
}
