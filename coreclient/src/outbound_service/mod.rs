// SPDX-FileCopyrightText: 2025 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

use std::{
    pin::Pin,
    sync::Arc,
    task::{Context, Poll},
    time::Duration,
};

use aircommon::{
    credentials::keys::{LeafSigningKey, UserSigningKey},
    identifiers::{QsClientId, UserId},
    utils::FibonacciBackoff,
};
use chrono::Utc;
use pin_project::pin_project;
use tokio::{
    sync::watch,
    time::{self, Instant},
};
use tokio_util::sync::{CancellationToken, WaitForCancellationFutureOwned};
use tracing::{debug, error, info};

use crate::{
    clients::api_clients::ApiClients,
    db::access::DbAccess,
    job::{Job, JobContext, JobContextDb, JobError},
    key_stores::MemoryUserKeyStore,
    outbound_service::error::RunResultExt,
    utils::global_lock::GlobalLock,
};

pub use timed_tasks::{APQ_KEY_PACKAGES, KEY_PACKAGES};

pub(crate) mod account_deletion;
mod attachment_recovery;
pub(crate) mod chat_message_queue;
mod chat_messages;
mod deleted_messages;
mod device_links;
pub(crate) mod error;
mod key_packages;
mod profile;
mod push_tokens;
mod reaction_queue;
mod reactions;
pub(crate) mod receipt_queue;
mod receipts;
mod redeemed_tokens;
mod request_closes;
pub(crate) mod resync;
mod retry;
mod retry_pending_chat_operations;
mod self_chat;
pub(crate) mod timed_tasks;

/// Cadence at which a started outbound service wakes itself to run scheduled work.
const PERIODIC_WAKE_INTERVAL: Duration = Duration::from_secs(60);

/// The outcome of sending one MLS application message.
enum SendOutcome {
    /// The DS accepted the message, or there is nothing left to send.
    Sent,
    /// A sibling took the generation first. The item stays queued and a later
    /// run re-encrypts it at a fresh generation.
    Collided,
}

/// A service which is responsible for processing outbound messages.
///
/// The service starts a background task which dequeues messages from the corresponding work queues.
/// The initial state of the service is `Stopped`, that is, the background task is not running. The
/// background task runs when the service is started, when there is a notification to run, and
/// periodically every [`PERIODIC_WAKE_INTERVAL`] while started. After doing the work once, it waits
/// for the next notification or wake, or stops if it is stopped.
#[derive(Debug)]
pub struct OutboundService<C: OutboundServiceWork = OutboundServiceContext> {
    context: Arc<C>,
    run_token_tx: watch::Sender<RunToken>,
}

impl<C: OutboundServiceWork> Clone for OutboundService<C> {
    fn clone(&self) -> Self {
        Self {
            context: self.context.clone(),
            run_token_tx: self.run_token_tx.clone(),
        }
    }
}

pub trait OutboundServiceWork: Clone + Send + 'static {
    fn work(
        &self,
        run_token: CancellationToken,
    ) -> impl Future<Output = Result<(), WorkAborted>> + Send;
}

/// Why a run stopped before all tasks were done.
#[derive(Debug)]
pub enum WorkAborted {
    /// The network is unavailable. The next run happens as usual.
    Interrupted,
    /// The server rate limited us. No run happens until the backoff passed,
    /// which is at least `retry_after`.
    BackOff { retry_after: Option<Duration> },
}

impl OutboundServiceWork for OutboundServiceContext {
    async fn work(&self, run_token: CancellationToken) -> Result<(), WorkAborted> {
        Box::pin(OutboundServiceContext::work(self, run_token)).await
    }
}

impl OutboundService<OutboundServiceContext> {
    pub(crate) fn new(
        db: DbAccess,
        api_clients: ApiClients,
        http_client: reqwest::Client,
        key_store: MemoryUserKeyStore,
        qs_client_id: QsClientId,
        global_lock: GlobalLock,
    ) -> Self {
        let context = OutboundServiceContext {
            db,
            api_clients,
            http_client,
            key_store,
            qs_client_id,
        };
        Self::with_context(context, global_lock)
    }

    /// Runs only the queued profile fetches, even if the background task is
    /// stopped.
    ///
    /// Unlike the rest of a run, profile fetches do not depend on the group
    /// states, so they are safe while the QS queue is being drained.
    pub(crate) async fn fetch_profiles(&self) {
        OutboundServiceContext::clone(&self.context)
            .fetch_profiles()
            .await;
    }
}

#[cfg(feature = "test_utils")]
impl OutboundService<OutboundServiceContext> {
    /// Runs only the queued chat message stage of a run.
    ///
    /// A test that injects a one-shot DS failure needs to know which request
    /// the failure lands on, which a full run does not guarantee.
    pub async fn send_queued_messages_once(&self) -> anyhow::Result<()> {
        self.context
            .send_queued_messages(
                &CancellationToken::new(),
                &mut std::collections::HashSet::new(),
            )
            .await?;
        Ok(())
    }

    /// Starts the background task, as processing the QS stream does once the
    /// queue is empty, and waits until its first run is done.
    pub async fn start_and_wait(&self) {
        self.start().await;
    }

    /// Wakes the background task, if it is started, and waits until its run is
    /// done. Returns right away if it is stopped.
    pub async fn wake_and_wait(&self) {
        self.notify_work().await;
    }
}

impl<C: OutboundServiceWork> OutboundService<C> {
    fn with_context(context: C, global_lock: GlobalLock) -> Self {
        Self::build(context, global_lock, PERIODIC_WAKE_INTERVAL)
    }

    fn build(context: C, global_lock: GlobalLock, wake_interval: Duration) -> Self {
        let (run_token_tx, run_token_rx) = watch::channel(RunToken::new_cancelled());
        let task = OutboundServiceTask {
            context: context.clone(),
            wake_interval,
        };
        tokio::spawn(task.run(run_token_rx, global_lock));
        Self {
            context: Arc::new(context),
            run_token_tx,
        }
    }

    /// Starts the background task.
    ///
    /// Returns a future which finishes when the background task is done.
    pub(crate) fn start(&self) -> WaitForDoneFuture {
        let mut done_token = None;
        self.run_token_tx.send_if_modified(|run_token| {
            if !run_token.rotate() {
                run_token.rotate_done();
            }
            done_token = Some(run_token.done.clone());
            true // notify the background task
        });
        debug!("starting background task");
        WaitForDoneFuture::new(done_token)
    }

    /// Notifies the background task to stop.
    ///
    /// Returns a futures which resolves when the background task fully stops.
    pub(crate) fn stop(&self) -> WaitForDoneFuture {
        let mut done_token = None;
        self.run_token_tx.send_if_modified(|run_token| {
            run_token.cancel();
            done_token = Some(run_token.done.clone());
            false // no more work => no need to wake up the background task
        });
        debug!("stopping background task");
        WaitForDoneFuture::new(done_token)
    }

    /// Notifies the background task about new work.
    fn notify_work(&self) -> WaitForDoneFuture {
        let mut done_token = None;
        let notified = self.run_token_tx.send_if_modified(|run_token| {
            if run_token.is_cancelled() {
                false
            } else {
                run_token.rotate_done();
                done_token = Some(run_token.done.clone());
                true
            }
        });
        debug!(?notified, "notifying background task about new work");
        WaitForDoneFuture::new(done_token)
    }

    pub(crate) fn notify_push_token_update(&self) -> WaitForDoneFuture {
        self.notify_work()
    }

    /// Wakes the outbound service to send a freshly enqueued pending chat
    /// operation.
    pub(crate) fn notify_pending_chat_operations(&self) -> WaitForDoneFuture {
        self.notify_work()
    }

    /// Wakes the outbound service to close freshly parked redundant requests.
    pub(crate) fn notify_request_closes(&self) -> WaitForDoneFuture {
        self.notify_work()
    }

    /// Wakes the outbound service to run freshly enqueued profile fetches.
    pub(crate) fn notify_profile_fetches(&self) -> WaitForDoneFuture {
        self.notify_work()
    }

    /// Wakes the outbound service to onboard a freshly linked device into the
    /// virtual client's existing groups.
    pub(crate) fn notify_vc_onboarding(&self) -> WaitForDoneFuture {
        self.notify_work()
    }

    /// Wakes the outbound service to run a key package upload that was made due.
    pub(crate) fn notify_key_package_upload(&self) -> WaitForDoneFuture {
        self.notify_work()
    }

    /// Wakes the outbound service to publish the connection packages of a
    /// username whose registration did not finish.
    pub(crate) fn notify_pending_usernames(&self) -> WaitForDoneFuture {
        self.notify_work()
    }

    /// Wakes the outbound service to continue a started account deletion.
    pub(crate) fn notify_account_deletion(&self) -> WaitForDoneFuture {
        self.notify_work()
    }

    /// Wakes the outbound service after an upload of a queued message is finished.
    pub(crate) fn notify_upload_finished(&self) -> WaitForDoneFuture {
        self.notify_work()
    }

    /// Runs the background task and waits until it is done.
    ///
    /// If the background is already running, just waits until it is done.
    /// During a rate limit backoff, returns without running the work.
    ///
    /// The task is stopped in any case.
    pub async fn run_once(&self) {
        self.start().await;
        self.stop().await;
    }
}

struct OutboundServiceTask<C> {
    context: C,
    wake_interval: Duration,
}

impl<C: OutboundServiceWork> OutboundServiceTask<C> {
    async fn run(self, mut run_token_rx: watch::Receiver<RunToken>, mut global_lock: GlobalLock) {
        let mut ticker = time::interval_at(
            time::Instant::now() + self.wake_interval,
            self.wake_interval,
        );
        ticker.set_missed_tick_behavior(time::MissedTickBehavior::Skip);

        let mut backoff_until: Option<Instant> = None;
        let mut backoff = FibonacciBackoff::new();

        loop {
            let (run_token, from_notification) = tokio::select! {
                changed = run_token_rx.changed() => {
                    if changed.is_err() {
                        break;
                    }
                    let run_token = run_token_rx.borrow_and_update().clone();
                    debug!(?run_token, "incoming work notification");
                    if run_token.is_cancelled() {
                        debug!("background work was cancelled");
                        run_token.mark_as_done();
                        continue;
                    }
                    if backoff_until.is_some() {
                        debug!("background work is backed-off");
                        run_token.mark_as_done();
                        continue;
                    }
                    (run_token, true)
                }
                _ = ticker.tick(), if backoff_until.is_none() => {
                    let run_token = run_token_rx.borrow().clone();
                    if run_token.is_cancelled() {
                        continue;
                    }
                    debug!("periodic wake");
                    (run_token, false)
                }
                _ = tokio::time::sleep_until(backoff_until.unwrap_or_else(Instant::now)), if backoff_until.is_some() => {
                    backoff_until = None;
                    debug!("ready to run after backoff");
                    let run_token = run_token_rx.borrow().clone();
                    if run_token.is_cancelled() {
                        debug!("cancelled during backoff");
                        continue;
                    }
                    (run_token, true)
                }
            };

            {
                // Another holder (e.g. a push worker in the same process) can keep the lock for a
                // whole run. The wait must stay cancellable, otherwise `stop()` hangs.
                let lock_result = tokio::select! {
                    result = global_lock.lock() => result,
                    _ = run_token.cancel.cancelled() => {
                        debug!("cancelled while waiting for global lock");
                        run_token.mark_as_done();
                        continue;
                    }
                };
                let _guard = match lock_result {
                    Ok(guard) => guard,
                    Err(error) => {
                        error!(
                            %error,
                            "failed to acquire global lock, skipping outbound service run"
                        );
                        // This run is skipped and the periodic wake retries the work soon. That is
                        // why the ticker is not reset here. The task must stay alive, because all
                        // awaiters of the done token would hang forever otherwise.
                        run_token.mark_as_done();
                        continue;
                    }
                };
                debug!("starting doing work in background task");
                match self.context.work(run_token.cancel.clone()).await {
                    Ok(()) => {
                        backoff.reset();
                    }
                    Err(WorkAborted::Interrupted) => {}
                    Err(WorkAborted::BackOff { retry_after }) => {
                        let delay = backoff.next_backoff().max(retry_after.unwrap_or_default());
                        info!(?delay, ?retry_after, "Backing off outbound service");
                        backoff_until = Some(Instant::now() + delay);
                    }
                }
                debug!("finished work in background task");
            }

            // We reset the ticker when the work was triggered by a notification.
            if from_notification {
                ticker.reset();
            }

            run_token.mark_as_done();
        }
    }
}

#[derive(Debug, Clone)]
pub struct OutboundServiceContext {
    db: DbAccess,
    api_clients: ApiClients,
    http_client: reqwest::Client,
    key_store: MemoryUserKeyStore,
    qs_client_id: QsClientId,
}

impl OutboundServiceContext {
    async fn execute_job<T, E, JobType>(&self, job: JobType) -> Result<T, JobError<E>>
    where
        T: Send,
        E: std::error::Error + Send + Sync + 'static,
        JobType: Job<Output = T, DomainError = E>,
    {
        let mut context = JobContext {
            api_clients: &self.api_clients,
            http_client: &self.http_client,
            db: JobContextDb::Db(self.db.clone()),
            key_store: &self.key_store,
            now: Utc::now(),
            qs_client_id: &self.qs_client_id,
        };
        let value = job.execute(&mut context).await?;
        Ok(value)
    }

    async fn work(&self, run_token: CancellationToken) -> Result<(), WorkAborted> {
        // Profiles are fetched concurrently to other tasks.
        let profiles_token = run_token.child_token();
        let fetch_profiles = self.spawn_fetch_profiles(&profiles_token);

        let result = self.run_tasks(&run_token).await;
        if result.is_err() {
            // Further requests would fail as well
            profiles_token.cancel();
        }
        // Hold the global lock until the fetch is done
        fetch_profiles.await;
        result
    }

    async fn run_tasks(&self, run_token: &CancellationToken) -> Result<(), WorkAborted> {
        self.perform_queued_resyncs(run_token)
            .await
            .or_abort("queued resyncs")?;

        // Nothing else is worth sending for an account that is being deleted,
        // or from a device that must reset itself.
        if Box::pin(self.run_account_deletion())
            .await
            .or_abort("account deletion")?
        {
            return Ok(());
        }

        Box::pin(self.advance_device_links(run_token))
            .await
            .or_abort("device links")?;

        let mut stale_groups = Box::pin(self.send_pending_chat_operations(run_token))
            .await
            .or_abort("pending chat operations")?;

        Box::pin(self.close_redundant_requests(run_token))
            .await
            .or_abort("redundant request closes")?;

        self.send_queued_receipts(run_token)
            .await
            .or_abort("queued receipts")?;

        self.send_redeemed_tokens(run_token)
            .await
            .or_abort("send redeemed tokens")?;

        self.send_deleted_messages(run_token)
            .await
            .or_abort("send deleted messages")?;

        attachment_recovery::recover_interrupted_attachment_uploads(&self.db)
            .await
            .or_abort("recover interrupted attachment uploads")?;

        self.send_queued_messages(run_token, &mut stale_groups)
            .await
            .or_abort("queued messages")?;

        self.send_queued_reactions(run_token)
            .await
            .or_abort("queued reactions")?;

        self.send_pending_push_token_updates(run_token)
            .await
            .or_abort("push token updates")?;

        Box::pin(self.execute_timed_tasks(run_token))
            .await
            .or_abort("timed tasks")?;

        Ok(())
    }

    fn signing_key(&self) -> &UserSigningKey {
        &self.key_store.signing_key
    }

    /// Returns the signing key to use for operations on `group_id`.
    ///
    /// The self group's leaves are signed with a per-device key that differs from
    /// the shared user credential key, so its messages and commits must be signed
    /// with that key. All other groups use the shared user signing key.
    async fn signer_for_group(
        &self,
        group_id: &openmls::group::GroupId,
    ) -> anyhow::Result<LeafSigningKey> {
        use crate::clients::own_client_info::OwnClientInfo;
        OwnClientInfo::signer_for_group(self.db.read().await?, group_id, self.signing_key()).await
    }

    fn user_id(&self) -> &UserId {
        self.signing_key().credential().user_id()
    }
}

/// A token send to the background task as work permit.
///
/// The token is stored in a [`tokio::sync::watch`] cell. Whenever, the token is updated, the
/// background task is woken up and uses the token to start work (if it is not running yet). When
/// the token is cancelled, the the background work (if any) is cancelled. There is no need to wake
/// up the background task in this case.
///
/// The token also contains a `done` token which is *shared* between the callers and the background
/// task. The background task uses it to mark the work as done. In case the run token is created
/// but the work is immediately cancelled such that the background task never receives the token,
/// the done token is cancelled too.
#[derive(Debug, Default, Clone)]
struct RunToken {
    cancel: CancellationToken,
    done: CancellationToken,
}

impl RunToken {
    fn new() -> Self {
        Default::default()
    }

    fn new_cancelled() -> Self {
        let run_token = RunToken::new();
        run_token.cancel();
        run_token.mark_as_done();
        run_token
    }

    fn is_cancelled(&self) -> bool {
        self.cancel.is_cancelled()
    }

    fn rotate(&mut self) -> bool {
        if self.is_cancelled() {
            *self = RunToken::new();
            true
        } else {
            false
        }
    }

    fn rotate_done(&mut self) -> bool {
        if self.done.is_cancelled() {
            self.done = CancellationToken::new();
            true
        } else {
            false
        }
    }

    fn cancel(&self) {
        self.cancel.cancel();
    }

    fn mark_as_done(&self) {
        self.done.cancel();
    }
}

/// A future that resolves when the background task is done.
///
/// This future is not marked as `must_use`, because the default usage of the apis returning this
/// futures is not wait for its completion.
#[pin_project]
pub struct WaitForDoneFuture {
    #[pin]
    done_fut: Option<WaitForCancellationFutureOwned>,
}

impl WaitForDoneFuture {
    fn new(done: Option<CancellationToken>) -> Self {
        Self {
            done_fut: done.map(|done| done.cancelled_owned()),
        }
    }
}

impl Future for WaitForDoneFuture {
    type Output = ();

    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        match self.project().done_fut.as_pin_mut() {
            Some(fut) => fut.poll(cx),
            None => Poll::Ready(()),
        }
    }
}

#[cfg(test)]
mod test {
    use std::{
        collections::VecDeque,
        sync::{
            Arc,
            atomic::{AtomicUsize, Ordering},
        },
        time::Duration,
    };

    use tokio::{
        sync::Notify,
        time::{sleep, timeout},
    };

    use crate::utils::init_test_tracing;

    use super::*;

    fn global_lock() -> GlobalLock {
        let temp_file = tempfile::NamedTempFile::new().unwrap();
        GlobalLock::from_path(temp_file.path()).unwrap()
    }

    #[derive(Default, Clone)]
    struct DelayedCounterContext {
        counter: Arc<AtomicUsize>,
    }

    impl OutboundServiceWork for DelayedCounterContext {
        async fn work(&self, run_token: CancellationToken) -> Result<(), WorkAborted> {
            debug!("starting work in delayed counter");
            sleep(Duration::from_millis(50)).await;
            if !run_token.is_cancelled() {
                debug!("+1 in delayed counter");
                self.counter.fetch_add(1, Ordering::SeqCst);
            } else {
                debug!("work cancelled");
            }
            Ok(())
        }
    }

    #[tokio::test]
    async fn start_triggers_work() {
        init_test_tracing();

        let context = DelayedCounterContext::default();
        let service = OutboundService::with_context(context.clone(), global_lock());

        service.start().await;

        assert_eq!(1, context.counter.load(Ordering::SeqCst));
    }

    #[cfg(not(target_os = "android"))]
    #[tokio::test]
    async fn lock_failure_does_not_kill_background_task() {
        init_test_tracing();

        let lock = GlobalLock::from_path("/nonexistent/outbound-service.lock")
            .expect("failed to create the global lock");
        let context = DelayedCounterContext::default();
        let service = OutboundService::with_context(context.clone(), lock);

        timeout(Duration::from_secs(5), service.start())
            .await
            .expect("start must not hang when the lock cannot be acquired");

        // Without the lock the work never runs.
        assert_eq!(0, context.counter.load(Ordering::SeqCst));

        // The background task is still alive and keeps serving new requests.
        timeout(Duration::from_secs(5), service.notify_work())
            .await
            .expect("notify_work must not hang when the lock cannot be acquired");
        timeout(Duration::from_secs(5), service.stop())
            .await
            .expect("stop must not hang when the lock cannot be acquired");
    }

    #[tokio::test]
    async fn stop_resolves_while_lock_is_held_elsewhere() {
        init_test_tracing();

        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("lockfile");

        let mut other = GlobalLock::from_path(&path).unwrap();
        let other_guard = other.lock().await.unwrap();

        let context = DelayedCounterContext::default();
        let service =
            OutboundService::with_context(context.clone(), GlobalLock::from_path(&path).unwrap());

        let start = service.start();
        tokio::pin!(start);
        timeout(Duration::from_millis(200), &mut start)
            .await
            .expect_err("start must be parked in the lock wait");

        timeout(Duration::from_secs(5), service.stop())
            .await
            .expect("stop must not be parked behind another lock holder");
        assert_eq!(0, context.counter.load(Ordering::SeqCst));

        // The background task is still alive and runs once the lock is free.
        drop(other_guard);
        timeout(Duration::from_secs(5), service.start())
            .await
            .expect("the background task must keep serving requests");
        assert_eq!(1, context.counter.load(Ordering::SeqCst));
    }

    /// A short wake interval used in tests so the periodic ticker fires quickly.
    const TEST_WAKE_INTERVAL: Duration = Duration::from_millis(20);

    #[tokio::test]
    async fn periodic_wake_runs_work_while_started() {
        init_test_tracing();

        let context = DelayedCounterContext::default();
        let service = OutboundService::build(context.clone(), global_lock(), TEST_WAKE_INTERVAL);

        service.start().await; // +1 => counter = 1
        assert_eq!(1, context.counter.load(Ordering::SeqCst));

        // Without any external notification, the periodic ticker wakes the started service and runs
        // work again once the interval elapses. We cannot use paused time here: the global lock
        // acquires via real SQLite I/O that virtual time cannot coordinate with. Instead we poll
        // until a second run lands, bounded so a regression that stops the ticker fails fast
        // instead of hanging.
        timeout(Duration::from_secs(5), async {
            while context.counter.load(Ordering::SeqCst) < 2 {
                sleep(TEST_WAKE_INTERVAL).await;
            }
        })
        .await
        .expect("periodic wake should run work again while started");
    }

    #[tokio::test]
    async fn periodic_wake_does_nothing_while_stopped() {
        init_test_tracing();

        let context = DelayedCounterContext::default();
        // Keep the service alive so its background task keeps ticking during the sleep.
        let _service = OutboundService::build(context.clone(), global_lock(), TEST_WAKE_INTERVAL);

        // The service starts in the stopped state; ticks must not run work.
        sleep(TEST_WAKE_INTERVAL * 5).await;

        assert_eq!(0, context.counter.load(Ordering::SeqCst));
    }

    #[tokio::test]
    async fn notify_work_does_not_start_work_when_stopped() {
        init_test_tracing();

        let context = DelayedCounterContext::default();
        let service = OutboundService::with_context(context.clone(), global_lock());

        service.stop().await;
        service.notify_work().await;

        assert_eq!(0, context.counter.load(Ordering::SeqCst));

        service.start().await;
        assert_eq!(1, context.counter.load(Ordering::SeqCst));
    }

    #[tokio::test]
    async fn stop_cancels_work() {
        init_test_tracing();

        let context = DelayedCounterContext::default();
        let service = OutboundService::with_context(context.clone(), global_lock());

        service.start();
        service.stop().await;

        assert_eq!(0, context.counter.load(Ordering::SeqCst));
    }

    #[tokio::test]
    async fn stop_and_wait() {
        init_test_tracing();

        let context = DelayedCounterContext::default();
        let service = OutboundService::with_context(context.clone(), global_lock());

        service.start().await; // +1 => counter = 1
        service.notify_work().await; // +1 => counter = 2
        service.notify_work(); // asynchronously
        timeout(Duration::from_millis(100), service.stop())
            .await
            .unwrap(); // cancelled
        assert_eq!(2, context.counter.load(Ordering::SeqCst));
    }

    /// Each notification of a started service triggers another run, and the returned future
    /// resolves once that run is done.
    #[tokio::test]
    async fn wait_for_idle() {
        init_test_tracing();

        let context = DelayedCounterContext::default();
        let service = OutboundService::with_context(context.clone(), global_lock());

        service.start().await;
        assert_eq!(1, context.counter.load(Ordering::SeqCst));

        // The run is triggered by the call itself. The future is only a handle to wait for
        // idle, also when held and awaited later. Waiting on the done futures instead of
        // sleeping keeps the test deterministic. A notification sent while a run is still in
        // flight coalesces with that run, so timing-based waits can observe fewer runs under
        // load.
        let idle = service.notify_work();
        idle.await;
        assert_eq!(2, context.counter.load(Ordering::SeqCst));

        service.notify_work().await;
        assert_eq!(3, context.counter.load(Ordering::SeqCst));
    }

    #[tokio::test]
    async fn start_is_idempotent() {
        init_test_tracing();

        let context = DelayedCounterContext::default();
        let service = OutboundService::with_context(context.clone(), global_lock());

        service.start();
        service.start();
        service.start();
        service.start().await;
        debug!("done waiting for the last start to finish");
        service.start();
        service.start();
        service.start();
        service.start().await;
        debug!("done waiting for the last start to finish");

        assert_eq!(2, context.counter.load(Ordering::SeqCst));
    }

    #[tokio::test]
    async fn run_once() {
        init_test_tracing();

        #[derive(Debug, Clone, Default)]
        struct MultiCounterContext {
            counter: Arc<AtomicUsize>,
        }

        impl OutboundServiceWork for MultiCounterContext {
            async fn work(&self, run_token: CancellationToken) -> Result<(), WorkAborted> {
                sleep(Duration::from_millis(30)).await;
                if !run_token.is_cancelled() {
                    self.counter.fetch_add(1, Ordering::SeqCst);
                }
                sleep(Duration::from_millis(30)).await;
                if !run_token.is_cancelled() {
                    self.counter.fetch_add(1, Ordering::SeqCst);
                }
                sleep(Duration::from_millis(30)).await;
                if !run_token.is_cancelled() {
                    self.counter.fetch_add(1, Ordering::SeqCst);
                }
                Ok(())
            }
        }

        let context = MultiCounterContext::default();
        let service = OutboundService::with_context(context.clone(), global_lock());

        service.run_once().await;
        assert_eq!(3, context.counter.load(Ordering::SeqCst));

        service.run_once().await;
        assert_eq!(6, context.counter.load(Ordering::SeqCst));

        service.run_once().await;
        assert_eq!(9, context.counter.load(Ordering::SeqCst));

        assert!(service.run_token_tx.subscribe().borrow().is_cancelled());
    }

    /// Returns the scripted outcomes run by run, then succeeds, and records
    /// when each run started.
    #[derive(Clone, Default)]
    struct ScriptedContext {
        outcomes: Arc<std::sync::Mutex<VecDeque<Result<(), WorkAborted>>>>,
        runs: Arc<std::sync::Mutex<Vec<Instant>>>,
    }

    impl ScriptedContext {
        fn new(outcomes: impl IntoIterator<Item = Result<(), WorkAborted>>) -> Self {
            Self {
                outcomes: Arc::new(std::sync::Mutex::new(outcomes.into_iter().collect())),
                runs: Default::default(),
            }
        }

        fn runs(&self) -> Vec<Instant> {
            self.runs.lock().unwrap().clone()
        }

        async fn wait_for_runs(&self, count: usize) -> Vec<Instant> {
            timeout(Duration::from_secs(10), async {
                while self.runs.lock().unwrap().len() < count {
                    sleep(Duration::from_millis(10)).await;
                }
            })
            .await
            .expect("runs did not happen in time");
            self.runs()
        }
    }

    impl OutboundServiceWork for ScriptedContext {
        async fn work(&self, _run_token: CancellationToken) -> Result<(), WorkAborted> {
            self.runs.lock().unwrap().push(Instant::now());
            self.outcomes.lock().unwrap().pop_front().unwrap_or(Ok(()))
        }
    }

    fn rate_limited(retry_after: Option<Duration>) -> Result<(), WorkAborted> {
        Err(WorkAborted::BackOff { retry_after })
    }

    #[tokio::test]
    async fn rate_limited_run_backs_off() {
        init_test_tracing();

        let context = ScriptedContext::new([rate_limited(None)]);
        let service = OutboundService::build(context.clone(), global_lock(), TEST_WAKE_INTERVAL);

        service.start().await;
        assert_eq!(context.runs().len(), 1);

        // Neither notifications nor periodic wakes run work during the backoff
        timeout(Duration::from_millis(500), service.notify_work())
            .await
            .expect("a notification during the backoff must be marked as done");
        sleep(Duration::from_millis(300)).await;
        assert_eq!(context.runs().len(), 1);

        let runs = context.wait_for_runs(2).await;
        assert!(runs[1] - runs[0] >= Duration::from_secs(1));
    }

    #[tokio::test]
    async fn backoff_waits_at_least_retry_after() {
        init_test_tracing();

        let retry_after = Duration::from_millis(1500);
        let context = ScriptedContext::new([rate_limited(Some(retry_after))]);
        let service = OutboundService::with_context(context.clone(), global_lock());

        service.start().await;

        let runs = context.wait_for_runs(2).await;
        assert!(runs[1] - runs[0] >= retry_after);
    }

    #[tokio::test]
    async fn successful_run_resets_backoff() {
        init_test_tracing();

        let context = ScriptedContext::new([rate_limited(None), Ok(()), rate_limited(None)]);
        let service = OutboundService::with_context(context.clone(), global_lock());

        service.start().await;
        context.wait_for_runs(2).await;

        service.notify_work().await;
        let runs = context.wait_for_runs(4).await;

        // Without the reset, the second backoff would be 2s
        let backoff = runs[3] - runs[2];
        assert!(backoff >= Duration::from_secs(1));
        assert!(backoff < Duration::from_secs(2), "backoff was {backoff:?}");
    }

    #[tokio::test]
    async fn network_error_does_not_back_off() {
        init_test_tracing();

        let context = ScriptedContext::new([Err(WorkAborted::Interrupted)]);
        let service = OutboundService::with_context(context.clone(), global_lock());

        service.start().await;
        timeout(Duration::from_millis(500), service.notify_work())
            .await
            .expect("the run after a network error must not wait");

        assert_eq!(context.runs().len(), 2);
    }

    #[tokio::test]
    async fn stop_during_backoff_skips_the_next_run() {
        init_test_tracing();

        let context = ScriptedContext::new([rate_limited(None)]);
        let service = OutboundService::with_context(context.clone(), global_lock());

        service.start().await;
        timeout(Duration::from_millis(500), service.stop())
            .await
            .expect("stop must not wait for the backoff");

        sleep(Duration::from_millis(1500)).await;
        assert_eq!(context.runs().len(), 1);
    }

    #[derive(Clone)]
    struct BlockingWork {
        gate: Arc<Notify>,
        started: Arc<Notify>,
    }

    impl OutboundServiceWork for BlockingWork {
        async fn work(&self, _run_token: CancellationToken) -> Result<(), WorkAborted> {
            self.started.notify_waiters();
            // Wait until the test explicitly releases the gate.
            self.gate.notified().await;
            Ok(())
        }
    }

    #[tokio::test]
    async fn stop_reuses_done_token_for_multiple_waiters() {
        let gate = Arc::new(Notify::new());
        let started = Arc::new(Notify::new());
        let context = BlockingWork {
            gate: gate.clone(),
            started: started.clone(),
        };
        let service = OutboundService::with_context(context, global_lock());

        // Start the worker; do not await the done future.
        service.start();

        // Wait until the background task started work.
        started.notified().await;

        let mut stop1 = Box::pin(service.stop());
        let mut stop2 = Box::pin(service.stop());
        // Both futures should remain pending until the gate is released.
        assert!(
            timeout(Duration::from_millis(10), &mut stop1)
                .await
                .is_err()
        );
        assert!(
            timeout(Duration::from_millis(10), &mut stop2)
                .await
                .is_err()
        );

        gate.notify_waiters();
        tokio::join!(stop1, stop2);
    }

    #[tokio::test]
    async fn stop_ready_after_previous_stop_completed() {
        let gate = Arc::new(Notify::new());
        let started = Arc::new(Notify::new());
        let context = BlockingWork {
            gate: gate.clone(),
            started: started.clone(),
        };
        let service = OutboundService::with_context(context, global_lock());

        service.start();
        started.notified().await;
        let stop_fut = service.stop();
        gate.notify_waiters();
        stop_fut.await;

        // Subsequent stop should resolve immediately using cached done token.
        assert!(
            timeout(Duration::from_millis(10), service.stop())
                .await
                .is_ok()
        );
    }
}
