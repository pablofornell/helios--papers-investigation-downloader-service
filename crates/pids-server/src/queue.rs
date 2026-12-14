//! The job queue: one running job at a time, oldest first.
//!
//! A single scheduler task starts and ends jobs, so a job never runs twice at once. User
//! actions change only the database state (compare-and-set) and tell the running job to
//! stop; they never wait for the storage or the network.
//!
//! The database can be slow. The engine runs on its own tokio runtime, and request
//! handlers use [`Queue::run`], so that only the engine and one extra thread ever wait
//! for it.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde::Serialize;
use tokio::runtime::Handle;
use tokio::sync::{Notify, broadcast, mpsc, oneshot};
use tokio::task::JoinHandle;
use tokio_util::sync::CancellationToken;

use crate::api::{ApiError, ErrorCode};
use crate::db::{Change, Db, DbError, Ending, JobError, JobRow, JobState, NewJob, Verified};
use crate::download::{Downloads, Fetched, Live, Progress, WaitReason};
use crate::names;
use crate::net::LinkError;
use crate::paper::Paper;
use crate::sources::bibtex;
use crate::storage::{Files, Place, Space, Storage, StorageError, lock};

/// A client that falls behind gets a new snapshot.
const EVENT_BUFFER: usize = 256;
/// Database calls of requests that wait for their turn; more wait before this.
const CALL_QUEUE: usize = 64;
/// Name of the folder for downloads in the data folder.
const TEMP_DIR: &str = "tmp";

/// `Job` of the API.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Job {
    pub id: String,
    pub paper: Paper,
    pub state: JobState,
    pub wait_reason: Option<WaitReason>,
    pub error: Option<ErrorView>,
    pub total_bytes: Option<u64>,
    pub done_bytes: u64,
    pub speed_bps: u64,
    pub attempts: u32,
    pub path: String,
    pub sha256: Option<String>,
    pub verified: Option<Verified>,
    pub created_at: String,
    pub started_at: Option<String>,
    pub finished_at: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ErrorView {
    pub code: String,
    pub message: String,
}

impl From<JobRow> for Job {
    fn from(row: JobRow) -> Self {
        Self {
            path: row.place.pdf_path(),
            id: row.id,
            paper: row.paper,
            state: row.state,
            wait_reason: None,
            error: row.error.map(|(code, message)| ErrorView { code, message }),
            total_bytes: row.total_bytes,
            done_bytes: row.done_bytes,
            speed_bps: 0,
            attempts: row.attempts,
            sha256: row.sha256,
            verified: row.verified,
            created_at: row.created_at,
            started_at: row.started_at,
            finished_at: row.finished_at,
        }
    }
}

/// `Queue` of the API.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct QueueStatus {
    pub paused: bool,
    pub next_start_at: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum StorageState {
    Ok,
    NotConfigured,
    NotInitialized,
    Unavailable,
}

/// Answer of `GET /api/storage`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct StorageStatus {
    pub state: StorageState,
    pub path: Option<String>,
    pub free_bytes: Option<u64>,
    pub total_bytes: Option<u64>,
    pub message: Option<String>,
}

/// Events for `GET /api/events`.
#[derive(Debug, Clone)]
pub enum Event {
    Job(Arc<Job>),
    JobRemoved(String),
    Storage(StorageStatus),
    Queue(QueueStatus),
}

#[derive(Debug, Clone)]
pub struct Options {
    /// Time between two progress updates.
    pub progress_interval: Duration,
    /// Longest time [`Queue::shutdown`] takes.
    pub shutdown: Duration,
    /// Longest wait for a storage that is not the configured one any more.
    pub old_storage_wait: Duration,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            progress_interval: Duration::from_millis(500),
            shutdown: Duration::from_secs(5),
            old_storage_wait: Duration::from_secs(10 * 60),
        }
    }
}

type Call = Box<dyn FnOnce() + Send>;

/// One thread for calls that may wait for the database.
struct CallThread {
    tx: mpsc::Sender<Call>,
}

impl CallThread {
    fn start() -> std::io::Result<Self> {
        let (tx, mut rx) = mpsc::channel::<Call>(CALL_QUEUE);
        std::thread::Builder::new()
            .name("pids-db".to_owned())
            .spawn(move || {
                while let Some(call) = rx.blocking_recv() {
                    // A panic is reported by its hook; its caller gets an error.
                    let _ = catch_unwind(AssertUnwindSafe(call));
                }
            })?;
        Ok(Self { tx })
    }

    /// Runs `f` on the thread, in the order of the calls. When the future is dropped, `f`
    /// runs completely or not at all.
    async fn run<T: Send + 'static>(
        &self,
        f: impl FnOnce() -> T + Send + 'static,
    ) -> Result<T, ApiError> {
        let gone = || ApiError::internal("a database call crashed");
        let (tx, rx) = oneshot::channel();
        let call = Box::new(move || {
            let _ = tx.send(f());
        });
        self.tx.send(call).await.map_err(|_| gone())?;
        rx.await.map_err(|_| gone())
    }
}

#[derive(Debug, thiserror::Error)]
pub enum StartError {
    #[error("{0}")]
    Db(#[from] DbError),
    #[error("{0}")]
    Io(#[from] std::io::Error),
}

struct Inner {
    db: Db,
    calls: CallThread,
    downloads: Downloads,
    storage: Storage,
    options: Options,
    temp_dir: PathBuf,
    active: Mutex<Option<Arc<Live>>>,
    status: Mutex<QueueStatus>,
    /// Last check of the configured storage; `None` before the first one.
    checked: Mutex<Option<(String, Result<Space, StorageError>)>>,
    check_turn: tokio::sync::Mutex<()>,
    /// Held while a job or the storage is read and sent, so that events never overtake
    /// each other. Remembers the last storage event.
    emit: Mutex<Option<StorageStatus>>,
    events: broadcast::Sender<Event>,
    wake_scheduler: Notify,
    wake_monitor: Notify,
    storage_back: Notify,
    shutdown: CancellationToken,
    tasks: Mutex<Vec<JoinHandle<()>>>,
}

/// Handle of the download engine. Cheap to clone. The methods that are not async may wait
/// for the database: on an async thread, call them inside [`Queue::run`].
#[derive(Clone)]
pub struct Queue {
    inner: Arc<Inner>,
}

impl Queue {
    /// Recovers from a crash and starts the engine on the runtime `engine`. Request
    /// handlers must not run there: the engine blocks its threads on the database.
    pub fn start(
        db: Db,
        downloads: Downloads,
        storage: Storage,
        data_dir: &std::path::Path,
        options: Options,
        engine: &Handle,
    ) -> Result<Self, StartError> {
        let recovered = db.reset_running()?;
        if recovered > 0 {
            tracing::info!(recovered, "jobs return to the queue after a restart");
        }
        let temp_dir = data_dir.join(TEMP_DIR);
        clear_dir(&temp_dir)?;
        let paused = db.paused()?;
        let inner = Arc::new(Inner {
            db,
            calls: CallThread::start()?,
            downloads,
            storage,
            options,
            temp_dir,
            active: Mutex::default(),
            status: Mutex::new(QueueStatus {
                paused,
                next_start_at: None,
            }),
            checked: Mutex::default(),
            check_turn: tokio::sync::Mutex::new(()),
            emit: Mutex::default(),
            events: broadcast::channel(EVENT_BUFFER).0,
            wake_scheduler: Notify::new(),
            wake_monitor: Notify::new(),
            storage_back: Notify::new(),
            shutdown: CancellationToken::new(),
            tasks: Mutex::default(),
        });
        *lock(&inner.tasks) = vec![
            engine.spawn(schedule(Arc::clone(&inner))),
            engine.spawn(monitor(Arc::clone(&inner))),
        ];
        Ok(Self { inner })
    }

    pub fn storage_ops(&self) -> &Storage {
        &self.inner.storage
    }

    pub fn subscribe(&self) -> broadcast::Receiver<Event> {
        self.inner.events.subscribe()
    }

    /// Runs `f` on the thread for database calls. When the future is dropped (the client
    /// went away), `f` runs completely or not at all.
    pub async fn run<T: Send + 'static>(
        &self,
        f: impl FnOnce(&Self) -> Result<T, ApiError> + Send + 'static,
    ) -> Result<T, ApiError> {
        let me = self.clone();
        self.inner.calls.run(move || f(&me)).await?
    }

    /// Checks a link to a PDF without the network.
    pub fn check_link(&self, url: &url::Url) -> Result<(), LinkError> {
        self.inner.downloads.check_link(url)
    }

    /// The folder for new jobs.
    pub fn paper_path(&self) -> Result<Option<String>, ApiError> {
        Ok(self.inner.db.paper_path()?)
    }

    pub fn set_paper_path(&self, path: &str) -> Result<(), ApiError> {
        Ok(self.inner.db.set_paper_path(path)?)
    }

    /// Adds a job for each paper. For one that has a job already, gives the id of that.
    pub fn add(&self, papers: Vec<Paper>) -> Result<Vec<Result<Job, String>>, ApiError> {
        let root = self.paper_path()?.ok_or_else(no_folder)?;
        let jobs: Vec<NewJob> = papers
            .into_iter()
            .map(|paper| NewJob {
                id: uuid::Uuid::new_v4().to_string(),
                place: Place {
                    root: root.clone(),
                    folder: names::folder(&paper),
                    stem: names::file_stem(&paper),
                },
                paper,
            })
            .collect();
        let inserted = self.inner.db.insert_jobs(&jobs)?;
        let mut results = Vec::with_capacity(jobs.len());
        for (job, inserted) in jobs.iter().zip(inserted) {
            results.push(match inserted {
                Ok(()) => {
                    self.inner.emit_job(&job.id);
                    Ok(self.brief(&job.id)?)
                }
                Err(there) => Err(there),
            });
        }
        self.inner.wake_scheduler.notify_one();
        Ok(results)
    }

    /// All jobs, newest first.
    pub fn list(&self) -> Result<Vec<Job>, ApiError> {
        let rows = self.inner.db.list_jobs()?;
        let jobs = rows.into_iter().rev();
        Ok(jobs.map(|r| without_abstract(self.inner.view(r))).collect())
    }

    /// A job with the abstract of its paper.
    pub fn get(&self, id: &str) -> Result<Job, ApiError> {
        let row = self.row(id)?;
        Ok(self.inner.view(row))
    }

    fn row(&self, id: &str) -> Result<JobRow, ApiError> {
        self.inner.db.get_job(id)?.ok_or_else(ApiError::not_found)
    }

    fn brief(&self, id: &str) -> Result<Job, ApiError> {
        Ok(without_abstract(self.get(id)?))
    }

    /// Where the files of a done job are.
    pub fn place_of_done(&self, id: &str) -> Result<Place, ApiError> {
        let row = self.row(id)?;
        if row.state == JobState::Done {
            Ok(row.place)
        } else {
            Err(refused(&row))
        }
    }

    /// BibTeX of all done jobs, or of these jobs in any state.
    pub fn bibtex(&self, ids: Option<&[String]>) -> Result<String, ApiError> {
        let rows = self.inner.db.list_jobs()?;
        let wanted = rows.iter().filter(|r| match ids {
            Some(ids) => ids.contains(&r.id),
            None => r.state == JobState::Done,
        });
        Ok(bibtex::write(wanted.map(|r| &r.paper)))
    }

    /// Cancels a job at once, whatever it waits for.
    pub fn cancel(&self, id: &str) -> Result<Job, ApiError> {
        if !self.inner.db.cancel_job(id)? {
            return Err(refused(&self.row(id)?));
        }
        if let Some(live) = self.inner.live_of(id) {
            live.stop.cancel();
        }
        self.changed(id)
    }

    /// Puts a failed or cancelled job back, for the current paper folder.
    pub fn retry(&self, id: &str) -> Result<Job, ApiError> {
        match self.inner.db.retry_job(id)? {
            Change::Done => self.changed(id),
            Change::Refused => Err(refused(&self.row(id)?)),
            Change::Duplicate => Err(ApiError::new(
                ErrorCode::InvalidState,
                "Another job has the same paper.",
            )),
        }
    }

    /// Deletes a done, failed or cancelled job. Its files stay.
    pub fn delete(&self, id: &str) -> Result<(), ApiError> {
        if !self.inner.db.delete_job(id)? {
            return Err(refused(&self.row(id)?));
        }
        let _order = lock(&self.inner.emit);
        let _ = self.inner.events.send(Event::JobRemoved(id.to_owned()));
        Ok(())
    }

    fn changed(&self, id: &str) -> Result<Job, ApiError> {
        self.inner.emit_job(id);
        self.inner.wake_scheduler.notify_one();
        self.brief(id)
    }

    /// A pause lets the running job finish and starts no other.
    pub fn set_paused(&self, paused: bool) -> Result<QueueStatus, ApiError> {
        self.inner.db.set_paused(paused)?;
        let status = self.inner.change_status(|s| {
            s.paused = paused;
            if paused {
                s.next_start_at = None;
            }
        });
        self.inner.wake_scheduler.notify_one();
        Ok(status)
    }

    pub fn status(&self) -> QueueStatus {
        lock(&self.inner.status).clone()
    }

    /// State of the configured storage. Never waits for it: it is the result of the last
    /// check.
    pub fn storage(&self) -> StorageStatus {
        self.inner.storage_status()
    }

    /// Checks the configured storage now. Call after a settings change or an
    /// initialization.
    pub async fn refresh_storage(&self) -> Result<StorageStatus, ApiError> {
        self.inner.check_storage().await?;
        self.inner.storage_back.notify_waiters();
        self.run(|q| Ok(q.storage())).await
    }

    /// Stops all work. Takes `Options::shutdown` at most, even when the storage or the
    /// database hangs. What a hung database could not save is repaired at the next start,
    /// like after a crash.
    pub async fn shutdown(&self) {
        self.inner.shutdown.cancel();
        let tasks = std::mem::take(&mut *lock(&self.inner.tasks));
        let stopping: Vec<_> = tasks.iter().map(JoinHandle::abort_handle).collect();
        let all = futures_util::future::join_all(tasks);
        let limit = self.inner.options.shutdown;
        if tokio::time::timeout(limit, all).await.is_err() {
            tracing::warn!("the download engine did not stop in time");
            for task in stopping {
                task.abort();
            }
        }
    }
}

pub fn no_folder() -> ApiError {
    ApiError::new(
        ErrorCode::NotInitialized,
        "Set the paper folder in the settings first.",
    )
}

fn refused(row: &JobRow) -> ApiError {
    ApiError::new(
        ErrorCode::InvalidState,
        format!(
            "This is not possible while the job is {}.",
            row.state.as_str()
        ),
    )
}

/// Lists and events leave the abstracts out: they are the largest part of a job.
fn without_abstract(mut job: Job) -> Job {
    job.paper.summary = None;
    job
}

/// Makes the folder and removes what an earlier run left in it.
fn clear_dir(dir: &std::path::Path) -> std::io::Result<()> {
    use std::os::unix::fs::DirBuilderExt;
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(dir)?;
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        if entry.file_type()?.is_file() {
            std::fs::remove_file(entry.path())?;
        }
    }
    Ok(())
}

impl Inner {
    fn live_of(&self, id: &str) -> Option<Arc<Live>> {
        lock(&self.active)
            .as_ref()
            .filter(|l| l.job_id == id)
            .cloned()
    }

    /// Adds the live numbers to a stored job.
    fn view(&self, row: JobRow) -> Job {
        let mut job = Job::from(row);
        if job.state == JobState::Running
            && let Some(live) = self.live_of(&job.id)
        {
            let progress = live.progress();
            job.total_bytes = progress.total;
            job.done_bytes = progress.done;
            job.speed_bps = progress.speed;
            job.attempts = progress.attempts;
            job.wait_reason = progress.wait;
        }
        job
    }

    fn emit_job(&self, id: &str) {
        let _order = lock(&self.emit);
        match self.db.get_job(id) {
            Ok(Some(row)) => {
                let job = without_abstract(self.view(row));
                let _ = self.events.send(Event::Job(Arc::new(job)));
            }
            Ok(None) => {}
            Err(e) => tracing::error!(error = %e, "cannot read a job"),
        }
    }

    fn change_status(&self, f: impl FnOnce(&mut QueueStatus)) -> QueueStatus {
        let mut status = lock(&self.status);
        let before = status.clone();
        f(&mut status);
        if *status != before {
            let _ = self.events.send(Event::Queue(status.clone()));
        }
        status.clone()
    }

    // ---- storage status ----

    fn storage_status(&self) -> StorageStatus {
        let mut status = StorageStatus {
            state: StorageState::NotConfigured,
            path: None,
            free_bytes: None,
            total_bytes: None,
            message: None,
        };
        let path = match self.db.paper_path() {
            Ok(Some(p)) => p,
            Ok(None) => return status,
            Err(e) => {
                tracing::error!(error = %e, "cannot read the settings");
                status.state = StorageState::Unavailable;
                return status;
            }
        };
        match &*lock(&self.checked) {
            Some((p, Ok(space))) if *p == path => {
                status.state = StorageState::Ok;
                status.free_bytes = Some(space.free_bytes);
                status.total_bytes = Some(space.total_bytes);
            }
            Some((p, Err(e))) if *p == path => {
                status.state = match e {
                    StorageError::NotInitialized => StorageState::NotInitialized,
                    _ => StorageState::Unavailable,
                };
                status.message = Some(e.to_string());
            }
            _ => {
                status.state = StorageState::Unavailable;
                status.message = Some("The storage was not checked yet.".to_owned());
            }
        }
        status.path = Some(path);
        status
    }

    fn emit_storage_if_changed(&self) {
        let mut last = lock(&self.emit);
        let status = self.storage_status();
        if last.as_ref() != Some(&status) {
            *last = Some(status.clone());
            let _ = self.events.send(Event::Storage(status));
        }
    }

    /// One at a time: an older result must not replace a newer one.
    async fn check_storage(self: &Arc<Self>) -> Result<(), ApiError> {
        let _turn = self.check_turn.lock().await;
        let me = Arc::clone(self);
        match self.calls.run(move || me.db.paper_path()).await? {
            Ok(Some(path)) => {
                let result = self.storage.probe(&path).await;
                let back = result.is_ok();
                let before = lock(&self.checked).replace((path, result));
                if back && matches!(before, Some((_, Err(_)))) {
                    self.storage_back.notify_waiters();
                }
            }
            Ok(None) => *lock(&self.checked) = None,
            Err(e) => tracing::error!(error = %e, "cannot read the settings"),
        }
        let me = Arc::clone(self);
        self.calls.run(move || me.emit_storage_if_changed()).await
    }

    // ---- the running job ----

    /// Runs one job from start to end.
    async fn run(&self, job: &JobRow) -> Result<(), DbError> {
        let live = Arc::new(Live::new(&job.id, self.shutdown.child_token()));
        // Registered before the state changes, so that a cancel right after the change
        // finds the token.
        *lock(&self.active) = Some(Arc::clone(&live));
        if !self.db.start_job(&job.id)? {
            *lock(&self.active) = None;
            return Ok(());
        }
        self.emit_job(&job.id);

        let temp = self.temp_dir.join(format!("{}.pdf", job.id));
        // `None` after a stop.
        let outcome = tokio::select! {
            biased;
            () = live.stop.cancelled() => None,
            outcome = self.work(job, &live, &temp) => Some(outcome),
            () = self.watch(&live) => None,
        };
        let _ = std::fs::remove_file(&temp);

        let progress = live.progress();
        let mut end = Ending {
            state: JobState::Queued,
            error: None,
            total_bytes: progress.total,
            done_bytes: progress.done,
            attempts: progress.attempts,
            sha256: None,
            verified: None,
        };
        match outcome {
            // For the end of the server: after a cancel the job is not running any more,
            // and this changes nothing.
            None => (end.total_bytes, end.done_bytes, end.attempts) = (None, 0, 0),
            Some(Ok(fetched)) => {
                end.state = JobState::Done;
                end.total_bytes = Some(fetched.size);
                end.done_bytes = fetched.size;
                end.sha256 = Some(fetched.sha256);
                end.verified = Some(fetched.verified);
            }
            Some(Err(e)) => {
                let (code, message) = (e.code, &e.message);
                tracing::warn!(job = job.id, code, message, "job failed");
                end.state = JobState::Failed;
                end.error = Some(e);
            }
        }
        self.db.end_job(&job.id, &end)?;
        *lock(&self.active) = None;
        self.emit_job(&job.id);
        self.wake_monitor.notify_one();
        Ok(())
    }

    async fn work(
        &self,
        job: &JobRow,
        live: &Live,
        temp: &std::path::Path,
    ) -> Result<Fetched, JobError> {
        self.check_space(&job.place.root)?;
        let fetched = self.downloads.fetch(&job.paper, temp, live).await?;
        let files = Files {
            job_id: job.id.clone(),
            pdf: temp.to_owned(),
            size: fetched.size,
            sha256: fetched.sha256.clone(),
            bib: bibtex::write([&job.paper]),
            json: serde_json::to_string_pretty(&job.paper).map_err(|e| JobError {
                code: "internal",
                message: e.to_string(),
            })?,
        };
        let mut away_since = None;
        loop {
            // Listens before the try, so that a storage that comes back during it counts.
            let back = self.storage_back.notified();
            let placed = self.storage.place(job.place.clone(), files.clone()).await;
            let Err(e) = placed else {
                return Ok(fetched);
            };
            if !e.is_away() {
                return Err(place_error(&e));
            }
            let since = *away_since.get_or_insert_with(Instant::now);
            let left = self
                .options
                .old_storage_wait
                .saturating_sub(since.elapsed());
            let old = self
                .db
                .paper_path()
                .is_ok_and(|p| p.as_ref() != Some(&job.place.root));
            if old && left.is_zero() {
                return Err(place_error(&e));
            }
            let waits = live.progress().wait == Some(WaitReason::StorageUnavailable);
            if !waits {
                tracing::warn!(job = job.id, error = %e, "the job waits for the storage");
                live.update(|p| p.wait = Some(WaitReason::StorageUnavailable));
                self.emit_job(&job.id);
                self.wake_monitor.notify_one();
            }
            let retry = self.storage.limits().storage_retry;
            let retry = if old { retry.min(left) } else { retry };
            tokio::select! {
                () = tokio::time::sleep(retry) => {}
                () = back => {}
            }
        }
    }

    /// Fails when the last check of the storage found no space: then a download is in vain.
    fn check_space(&self, root: &str) -> Result<(), JobError> {
        let reserve = self.storage.limits().reserve_bytes;
        match &*lock(&self.checked) {
            Some((path, Ok(space))) if path == root && space.free_bytes < reserve => {
                let message = "The storage has no free space for another file.";
                Err(place_error(&StorageError::NoSpace(message.to_owned())))
            }
            _ => Ok(()),
        }
    }

    /// Measures the speed and sends progress events.
    async fn watch(&self, live: &Live) {
        let mut last = live.progress();
        let mut last_tick = Instant::now();
        let mut speed = 0.0;
        loop {
            tokio::time::sleep(self.options.progress_interval).await;
            let elapsed = last_tick.elapsed().as_secs_f64().max(0.001);
            last_tick = Instant::now();
            let received = live.progress().received;
            let now = received.saturating_sub(last.received) as f64 / elapsed;
            speed = if speed == 0.0 {
                now
            } else {
                speed * 0.6 + now * 0.4
            };
            if speed < 1.0 {
                speed = 0.0;
            }
            live.update(|p: &mut Progress| p.speed = speed as u64);
            let view = live.progress();
            if view != last {
                self.emit_job(&live.job_id);
            }
            last = view;
        }
    }
}

fn place_error(e: &StorageError) -> JobError {
    let code = match e {
        StorageError::NoSpace(_) => "insufficient_space",
        StorageError::InvalidPath(_) | StorageError::NotAllowed => "invalid_path",
        _ => "storage_unavailable",
    };
    JobError {
        code,
        message: e.to_string(),
    }
}

async fn schedule(inner: Arc<Inner>) {
    while !inner.shutdown.is_cancelled() {
        let again = match step(&inner).await {
            Ok(Step::Again) => continue,
            Ok(Step::Wait(time)) => time,
            Err(e) => {
                tracing::error!(error = %e, "database error in the scheduler");
                *lock(&inner.active) = None;
                // The last job may still be marked as running.
                let _ = inner.db.reset_running();
                Some(Duration::from_secs(1))
            }
        };
        let timer = async {
            match again {
                Some(time) => tokio::time::sleep(time).await,
                None => std::future::pending().await,
            }
        };
        tokio::select! {
            () = inner.shutdown.cancelled() => return,
            () = inner.wake_scheduler.notified() => {}
            () = timer => {}
        }
    }
}

enum Step {
    Again,
    /// Nothing to do for this time, or until something changes.
    Wait(Option<Duration>),
}

/// Runs the oldest queued job, if it can start now.
async fn step(inner: &Inner) -> Result<Step, DbError> {
    let paused = lock(&inner.status).paused;
    let job = if paused {
        None
    } else {
        inner.db.next_queued()?
    };
    let wait = job
        .as_ref()
        .and_then(|j| inner.downloads.must_wait(&j.paper));
    let (time, until) = wait.unzip();
    // A pause that came in between stays without a time.
    let status = inner.change_status(|s| s.next_start_at = until.filter(|_| !s.paused));
    match job {
        Some(job) if time.is_none() && !status.paused => {
            inner.run(&job).await?;
            Ok(Step::Again)
        }
        _ => Ok(Step::Wait(time)),
    }
}

/// Keeps the state of the configured storage fresh.
async fn monitor(inner: Arc<Inner>) {
    let interval = inner.storage.limits().probe_interval;
    let work = async {
        loop {
            // An error is already in the log.
            let _ = inner.check_storage().await;
            tokio::select! {
                () = tokio::time::sleep(interval) => {}
                () = inner.wake_monitor.notified() => {}
            }
        }
    };
    tokio::select! {
        () = inner.shutdown.cancelled() => {}
        () = work => {}
    }
}
