//! Access to the paper folder, which may be an NFS `hard` mount where any call can hang
//! forever.
//!
//! Rules that everything here follows:
//! - File system calls run on plain OS threads, never on async threads and never on
//!   tokio's blocking pool (dropping a runtime waits for that pool). Each kind of call has
//!   a fixed number of threads per root, so hung calls cannot pile up.
//! - Every path below the root is walked one segment at a time from an open root
//!   descriptor, without following symlinks.
//! - Nothing is written unless the marker file `.pids-root` is present in the very
//!   directory that was opened. The root itself is never created.

use std::collections::HashMap;
use std::fs::File;
use std::io::{self, Read, Write};
use std::os::fd::{AsFd, OwnedFd};
use std::os::unix::fs::FileExt;
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant, SystemTime};

use rustix::fs::{AtFlags, CWD, Dir, FileType, Mode, OFlags, ResolveFlags, Stat};
use rustix::io::Errno;
use serde::Serialize;
use sha2::{Digest, Sha256};
use tokio::sync::{Semaphore, oneshot};

use crate::api::{ApiError, ErrorCode};

pub const MARKER: &str = ".pids-root";
pub const TEMP_DIR: &str = ".pids";

const MARKER_TEXT: &[u8] =
    b"PIDS paper folder. Do not delete: without this file PIDS writes nothing here.\n";
/// Lanes in use at the same time; beyond this new calls fail.
const MAX_LANES: usize = 16;
/// Parts of PDF files that are read at the same time, per root.
const READERS: usize = 8;
const COPY_BUFFER: usize = 1024 * 1024;
/// Data is synced after this many bytes, so that no single call takes long.
const SYNC_EVERY: u64 = 16 * 1024 * 1024;
/// A temporary file of this age belongs to no running server.
const STALE_PART: Duration = Duration::from_secs(24 * 60 * 60);

pub(crate) fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Time and size limits. Tests shorten them.
#[derive(Debug, Clone)]
pub struct Limits {
    /// Longest wait for a storage check or for one part of a file.
    pub probe_timeout: Duration,
    /// Time between two checks of the configured storage.
    pub probe_interval: Duration,
    /// Placing a file counts as stalled after this long without progress.
    pub write_stall: Duration,
    /// Wait before a job tries an unavailable storage again.
    pub storage_retry: Duration,
    /// Free space that must remain.
    pub reserve_bytes: u64,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            probe_timeout: Duration::from_secs(10),
            probe_interval: Duration::from_secs(15),
            write_stall: Duration::from_secs(30),
            storage_retry: Duration::from_secs(15),
            reserve_bytes: 1024 * 1024 * 1024,
        }
    }
}

/// The kinds of storage calls a test hook can delay or fail.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FsOp {
    OpenRoot,
    Read,
    Write,
    Rename,
}

/// Runs on the storage thread before the call. May block; an error replaces the call.
pub type FsHook = Arc<dyn Fn(FsOp, &str) -> io::Result<()> + Send + Sync>;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum StorageError {
    #[error("{0}")]
    InvalidPath(String),
    #[error("The folder is not below an allowed root.")]
    NotAllowed,
    #[error("The marker file {MARKER} is missing: the storage is not mounted or not initialized.")]
    NotInitialized,
    #[error("{0}")]
    Unavailable(String),
    #[error("The storage does not answer.")]
    Stalled,
    #[error("{0}")]
    NoSpace(String),
    /// A permanent failure, for example missing permissions.
    #[error("{0}")]
    Failed(String),
    #[error("The operation was stopped.")]
    Aborted,
}

impl StorageError {
    fn io(what: &str, e: &io::Error) -> Self {
        let message = format!("{what}: {e}");
        let Some(errno) = e.raw_os_error().map(Errno::from_raw_os_error) else {
            return Self::Failed(message);
        };
        match errno {
            Errno::NOSPC | Errno::DQUOT => Self::NoSpace(message),
            Errno::IO
            | Errno::STALE
            | Errno::NOTCONN
            | Errno::NOENT
            | Errno::NODEV
            | Errno::NXIO
            | Errno::TIMEDOUT
            | Errno::HOSTDOWN
            | Errno::HOSTUNREACH
            | Errno::NETUNREACH
            | Errno::CONNREFUSED
            | Errno::CONNRESET
            | Errno::SHUTDOWN => Self::Unavailable(message),
            Errno::LOOP | Errno::NOTDIR | Errno::ISDIR | Errno::NAMETOOLONG | Errno::INVAL => {
                Self::InvalidPath(message)
            }
            _ => Self::Failed(message),
        }
    }

    /// The storage is away: the same call can work later.
    pub fn is_away(&self) -> bool {
        matches!(
            self,
            Self::NotInitialized | Self::Unavailable(_) | Self::Stalled | Self::Aborted
        )
    }
}

/// Adds the context of a storage call to its error.
trait IoContext<T> {
    fn during(self, what: &str) -> Result<T, StorageError>;
}

impl<T, E: Into<io::Error>> IoContext<T> for Result<T, E> {
    fn during(self, what: &str) -> Result<T, StorageError> {
        self.map_err(|e| StorageError::io(what, &e.into()))
    }
}

impl From<StorageError> for ApiError {
    fn from(e: StorageError) -> Self {
        let code = match e {
            StorageError::InvalidPath(_) => ErrorCode::InvalidPath,
            StorageError::NotAllowed => ErrorCode::PathNotAllowed,
            StorageError::NotInitialized => ErrorCode::NotInitialized,
            StorageError::Unavailable(_)
            | StorageError::Stalled
            | StorageError::NoSpace(_)
            | StorageError::Failed(_)
            | StorageError::Aborted => ErrorCode::StorageUnavailable,
        };
        Self::new(code, e.to_string())
    }
}

// ---- paths ----

/// Checks a configured root and drops trailing slashes and `.` segments.
pub fn normalize_root(raw: &str) -> Result<String, StorageError> {
    let bad = |why: &str| Err(StorageError::InvalidPath(format!("The path {why}.")));
    let path = Path::new(raw);
    if !path.is_absolute() {
        return bad("must be absolute");
    }
    if raw.chars().any(char::is_control) {
        return bad("contains a control character");
    }
    if path.components().any(|c| matches!(c, Component::ParentDir)) {
        return bad("contains \"..\"");
    }
    let normalized: PathBuf = path.components().collect();
    match normalized.to_str() {
        Some(s) => Ok(s.to_owned()),
        None => bad("is not valid text"),
    }
}

/// The last check of a name from [`crate::names`] or the database before it is used.
fn check_name(name: &str) -> Result<(), StorageError> {
    let bad = name.is_empty()
        || name.starts_with('.')
        || name.len() > 200
        || name.contains(['/', '\\'])
        || name.chars().any(char::is_control);
    if bad {
        return Err(StorageError::InvalidPath(format!("Unsafe name {name:?}.")));
    }
    Ok(())
}

// ---- directory access without symlinks ----

const DIR_FLAGS: OFlags = OFlags::RDONLY
    .union(OFlags::DIRECTORY)
    .union(OFlags::NOFOLLOW)
    .union(OFlags::CLOEXEC);

/// NONBLOCK: a FIFO placed at the path must not block the open. No effect on regular files.
const FILE_FLAGS: OFlags = OFlags::NOFOLLOW
    .union(OFlags::CLOEXEC)
    .union(OFlags::NONBLOCK);

/// Opens the folder `name` in `dir`, never through a symlink.
fn open_dir(dir: &OwnedFd, name: &str) -> io::Result<OwnedFd> {
    Ok(rustix::fs::openat(dir, name, DIR_FLAGS, Mode::empty())?)
}

/// The same, but a missing folder is created (and its parent synced).
fn make_dir(dir: &OwnedFd, name: &str) -> io::Result<OwnedFd> {
    match rustix::fs::mkdirat(dir, name, Mode::from_raw_mode(0o777)) {
        Ok(()) => rustix::fs::fsync(dir)?,
        Err(Errno::EXIST) => {}
        Err(e) => return Err(e.into()),
    }
    open_dir(dir, name)
}

/// `stat` of `name` in `dir` without following symlinks; `None` if it does not exist.
fn stat_in(dir: impl AsFd, name: &str) -> io::Result<Option<Stat>> {
    match rustix::fs::statat(dir, name, AtFlags::SYMLINK_NOFOLLOW) {
        Ok(s) => Ok(Some(s)),
        Err(Errno::NOENT) => Ok(None),
        Err(e) => Err(e.into()),
    }
}

fn is_regular(stat: &Stat) -> bool {
    FileType::from_raw_mode(stat.st_mode) == FileType::RegularFile
}

/// Opens a regular file to read; `None` when there is none.
fn open_file(dir: &OwnedFd, name: &str) -> io::Result<Option<File>> {
    // Looked at first: opening a device can have effects.
    if !stat_in(dir, name)?.is_some_and(|s| is_regular(&s)) {
        return Ok(None);
    }
    let file: File = match rustix::fs::openat(dir, name, FILE_FLAGS | OFlags::RDONLY, Mode::empty())
    {
        Err(Errno::NOENT | Errno::LOOP) => return Ok(None),
        other => other?.into(),
    };
    Ok(file.metadata()?.is_file().then_some(file))
}

fn create_new(dir: &OwnedFd, name: &str) -> io::Result<File> {
    let flags = FILE_FLAGS | OFlags::WRONLY | OFlags::CREATE | OFlags::EXCL;
    let fd = rustix::fs::openat(dir, name, flags, Mode::from_raw_mode(0o666))?;
    Ok(fd.into())
}

fn remove(dir: &OwnedFd, name: &str) -> io::Result<()> {
    match rustix::fs::unlinkat(dir, name, AtFlags::empty()) {
        Ok(()) | Err(Errno::NOENT) => Ok(()),
        Err(e) => Err(e.into()),
    }
}

/// An open, allowed root directory.
struct RootDir {
    fd: OwnedFd,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Space {
    pub free_bytes: u64,
    pub total_bytes: u64,
}

impl RootDir {
    fn has_marker(&self) -> Result<bool, StorageError> {
        Ok(stat_in(&self.fd, MARKER)
            .during("Cannot read the marker file")?
            .is_some_and(|s| is_regular(&s)))
    }

    fn check_marker(&self) -> Result<(), StorageError> {
        if self.has_marker()? {
            Ok(())
        } else {
            Err(StorageError::NotInitialized)
        }
    }

    fn space(&self) -> Result<Space, StorageError> {
        let v = rustix::fs::fstatvfs(&self.fd).during("Cannot read the free space")?;
        Ok(Space {
            free_bytes: v.f_bavail.saturating_mul(v.f_frsize),
            total_bytes: v.f_blocks.saturating_mul(v.f_frsize),
        })
    }
}

// ---- storage handle ----

/// Answer of `POST /api/storage/test` and `/initialize`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct StorageTest {
    pub path: String,
    pub exists: bool,
    pub writable: bool,
    pub initialized: bool,
    pub filesystem: Option<String>,
    pub is_network: bool,
    pub free_bytes: Option<u64>,
    pub total_bytes: Option<u64>,
    pub message: Option<String>,
}

/// Where the files of a job go: `<root>/<folder>/<stem>.pdf`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Place {
    pub root: String,
    pub folder: String,
    pub stem: String,
}

impl Place {
    pub fn pdf_path(&self) -> String {
        let root = self.root.trim_end_matches('/');
        format!("{root}/{}/{}.pdf", self.folder, self.stem)
    }
}

/// The files of a finished download.
#[derive(Debug, Clone)]
pub struct Files {
    pub job_id: String,
    /// On the local disk.
    pub pdf: PathBuf,
    pub size: u64,
    pub sha256: String,
    pub bib: String,
    pub json: String,
}

/// Between a storage thread and the one who waits for it.
struct Ctl {
    /// Nobody waits any more: do not start another step.
    abandoned: AtomicBool,
    start: Instant,
    /// Milliseconds since `start` of the last progress.
    touched: AtomicU64,
}

impl Ctl {
    /// Call between steps: records progress, and ends work that nobody wants.
    fn check(&self) -> Result<(), StorageError> {
        let now = self.start.elapsed().as_millis() as u64;
        self.touched.store(now, Ordering::Relaxed);
        if self.abandoned.load(Ordering::Relaxed) {
            Err(StorageError::Aborted)
        } else {
            Ok(())
        }
    }

    fn touched(&self) -> Instant {
        self.start + Duration::from_millis(self.touched.load(Ordering::Relaxed))
    }
}

/// Calls of one kind on one root, with their own threads.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Lane {
    Check,
    Place,
    Read,
}

struct Inner {
    allowed_roots: Vec<PathBuf>,
    limits: Limits,
    hook: Option<FsHook>,
    lanes: Mutex<HashMap<(Lane, String), Arc<Semaphore>>>,
}

/// Cheap to clone; clones share the bookkeeping of running storage calls.
#[derive(Clone)]
pub struct Storage {
    inner: Arc<Inner>,
}

impl Storage {
    pub fn new(allowed_roots: Vec<PathBuf>, limits: Limits, hook: Option<FsHook>) -> Self {
        Self {
            inner: Arc::new(Inner {
                allowed_roots,
                limits,
                hook,
                lanes: Mutex::default(),
            }),
        }
    }

    pub fn limits(&self) -> &Limits {
        &self.inner.limits
    }

    // ---- blocking parts: call only on a storage thread ----

    fn hook(&self, op: FsOp, path: &str) -> io::Result<()> {
        self.inner.hook.as_ref().map_or(Ok(()), |h| h(op, path))
    }

    /// Opens a root after checking that its real path is below an allowed root.
    fn open_unmarked(&self, root: &str) -> Result<RootDir, StorageError> {
        const WHAT: &str = "Cannot open the folder";
        self.hook(FsOp::OpenRoot, root).during(WHAT)?;
        let allowed = &self.inner.allowed_roots;
        let by_name = |a: &PathBuf| Path::new(root).starts_with(a);
        let real = match std::fs::canonicalize(root) {
            // Says nothing about which folders exist elsewhere.
            Err(_) if !allowed.iter().any(by_name) => return Err(StorageError::NotAllowed),
            other => other.during(WHAT)?,
        };
        // The roots that match by name come first, so that an allowed root which hangs
        // does not block the others.
        let (mut roots, others): (Vec<_>, Vec<_>) = allowed.iter().partition(|a| by_name(a));
        roots.extend(others);
        let mut found = false;
        for a in roots {
            match std::fs::canonicalize(a) {
                Ok(a) => found = real.starts_with(a),
                // The allowed folder of this root failed: wait, do not refuse.
                Err(e) if by_name(a) => return Err(e).during("Cannot open the allowed folder"),
                Err(_) => {}
            }
            if found {
                break;
            }
        }
        if !found {
            return Err(StorageError::NotAllowed);
        }
        // `real` has no symlinks; one that appears now makes the open fail.
        let resolve = ResolveFlags::NO_SYMLINKS;
        let fd = rustix::fs::openat2(CWD, &real, DIR_FLAGS, Mode::empty(), resolve).during(WHAT)?;
        Ok(RootDir { fd })
    }

    /// Opens an initialized root.
    fn open_root(&self, root: &str) -> Result<RootDir, StorageError> {
        let dir = self.open_unmarked(root)?;
        dir.check_marker()?;
        Ok(dir)
    }

    fn test_blocking(&self, path: &str, ctl: &Ctl) -> Result<StorageTest, StorageError> {
        let mut t = StorageTest {
            path: path.to_owned(),
            exists: false,
            writable: false,
            initialized: false,
            filesystem: None,
            is_network: false,
            free_bytes: None,
            total_bytes: None,
            message: None,
        };
        let root = match self.open_unmarked(path) {
            Ok(r) => r,
            Err(e @ StorageError::Unavailable(_)) => {
                t.message = Some(e.to_string());
                return Ok(t);
            }
            Err(e) => return Err(e),
        };
        t.exists = true;
        match self.describe(&root, &mut t, ctl) {
            Ok(()) => t.writable = true,
            Err(e) => t.message = Some(e.to_string()),
        }
        Ok(t)
    }

    fn describe(&self, root: &RootDir, t: &mut StorageTest, ctl: &Ctl) -> Result<(), StorageError> {
        t.initialized = root.has_marker()?;
        let fs = rustix::fs::fstatfs(&root.fd).during("Cannot read the file system type")?;
        let (name, network) = filesystem_name(fs.f_type as u32);
        t.filesystem = name.map(str::to_owned);
        t.is_network = network;
        let space = root.space()?;
        t.free_bytes = Some(space.free_bytes);
        t.total_bytes = Some(space.total_bytes);
        self.write_test(root, ctl)
    }

    /// Creates, writes, syncs, renames and removes a file with a unique name.
    fn write_test(&self, root: &RootDir, ctl: &Ctl) -> Result<(), StorageError> {
        const WHAT: &str = "The write test failed";
        let first = format!(".pids-test-{}", uuid::Uuid::new_v4());
        let second = format!("{first}-renamed");
        self.hook(FsOp::Write, &first).during(WHAT)?;
        ctl.check()?;
        let mut file = create_new(&root.fd, &first).during(WHAT)?;
        let result = (|| {
            file.write_all(b"PIDS write test\n").during(WHAT)?;
            file.sync_all().during(WHAT)?;
            ctl.check()?;
            rustix::fs::renameat(&root.fd, &first, &root.fd, &second).during(WHAT)
        })();
        // Both names: a rename that failed may have happened on the server.
        let removed = remove(&root.fd, &first).and_then(|()| remove(&root.fd, &second));
        result?;
        removed.during(WHAT)
    }

    fn initialize_blocking(&self, path: &str, ctl: &Ctl) -> Result<StorageTest, StorageError> {
        const WHAT: &str = "Cannot create the marker file";
        let root = match self.open_unmarked(path) {
            Err(StorageError::Unavailable(m)) => return Err(StorageError::InvalidPath(m)),
            other => other?,
        };
        if !root.has_marker()? {
            self.hook(FsOp::Write, MARKER).during(WHAT)?;
            ctl.check()?;
            match create_new(&root.fd, MARKER) {
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
                file => {
                    let mut file = file.during(WHAT)?;
                    file.write_all(MARKER_TEXT).during(WHAT)?;
                    file.sync_all().during(WHAT)?;
                    rustix::fs::fsync(&root.fd).during(WHAT)?;
                }
            }
        }
        self.test_blocking(path, ctl)
    }

    /// Copies the files of a job to the storage. Each file appears under its final name
    /// only when it is complete and synced. Runs again from the start after any error.
    fn place_blocking(&self, place: &Place, files: &Files, ctl: &Ctl) -> Result<(), StorageError> {
        let Place { folder, stem, .. } = place;
        for name in [folder, stem, &files.job_id] {
            check_name(name)?;
        }
        let root = self.open_root(&place.root)?;
        ctl.check()?;
        let needed = files.size.saturating_add(self.inner.limits.reserve_bytes);
        if root.space()?.free_bytes < needed {
            return Err(StorageError::NoSpace(
                "The storage has not enough free space.".to_owned(),
            ));
        }
        let temp_dir = make_dir(&root.fd, TEMP_DIR).during("Cannot open the temporary folder")?;
        let folder = make_dir(&root.fd, folder).during("Cannot open the folder of the year")?;
        remove_stale_parts(&temp_dir);
        let pdf = format!("{stem}.pdf");
        let dirs = (&root, &temp_dir, &folder);
        ctl.check()?;
        if !same_content(&folder, &pdf, files, ctl)? {
            let mut source = File::open(&files.pdf).map_err(|e| {
                StorageError::Failed(format!("Cannot read the local temporary file: {e}"))
            })?;
            let hash = self.put(dirs, &pdf, files, &mut source, ctl, Some(&files.sha256));
            hash?;
        }
        for (extension, text) in [("bib", &files.bib), ("json", &files.json)] {
            let name = format!("{stem}.{extension}");
            self.put(dirs, &name, files, &mut text.as_bytes(), ctl, None)?;
        }
        rustix::fs::fsync(&folder).during("Cannot sync the folder")
    }

    /// Writes one file through `.pids/<job>.part`.
    fn put(
        &self,
        (root, temp_dir, folder): (&RootDir, &OwnedFd, &OwnedFd),
        name: &str,
        files: &Files,
        source: &mut dyn Read,
        ctl: &Ctl,
        sha256: Option<&str>,
    ) -> Result<(), StorageError> {
        const WHAT: &str = "Cannot write to the storage";
        let part = format!("{}.part", files.job_id);
        remove(temp_dir, &part).during(WHAT)?;
        self.hook(FsOp::Write, name).during(WHAT)?;
        ctl.check()?;
        let mut file = create_new(temp_dir, &part).during(WHAT)?;
        let result = (|| {
            let mut hash = Sha256::new();
            let mut buffer = vec![0; COPY_BUFFER];
            let mut unsynced = 0;
            loop {
                let n = match source.read(&mut buffer) {
                    Ok(0) => break,
                    Ok(n) => n,
                    Err(e) => {
                        return Err(StorageError::Failed(format!(
                            "Cannot read the local temporary file: {e}"
                        )));
                    }
                };
                hash.update(&buffer[..n]);
                file.write_all(&buffer[..n]).during(WHAT)?;
                unsynced += n as u64;
                if unsynced >= SYNC_EVERY {
                    file.sync_data().during(WHAT)?;
                    unsynced = 0;
                }
                ctl.check()?;
            }
            file.sync_all().during(WHAT)?;
            if sha256.is_some_and(|want| want != hex::encode(hash.finalize())) {
                return Err(StorageError::Failed(
                    "The local temporary file changed.".to_owned(),
                ));
            }
            self.hook(FsOp::Rename, name).during(WHAT)?;
            // The last look before the file appears: the marker can be gone by now, and the
            // user can have cancelled.
            root.check_marker()?;
            ctl.check()?;
            rustix::fs::renameat(temp_dir, &part, folder, name).during(WHAT)
        })();
        if result.is_err() {
            let _ = remove(temp_dir, &part);
        }
        result
    }

    // ---- bounded calls ----

    /// Runs `f` on its own thread, at most `permits` per lane and root, and waits for
    /// `timeout` without progress at most. A hung call keeps its permit, so that later
    /// calls wait (and fail) instead of adding threads.
    async fn bounded<T: Send + 'static>(
        &self,
        lane: Lane,
        root: &str,
        f: impl FnOnce(&Self, &Ctl) -> Result<T, StorageError> + Send + 'static,
    ) -> Result<T, StorageError> {
        let (permits, timeout) = match lane {
            Lane::Check => (1, self.inner.limits.probe_timeout),
            Lane::Read => (READERS, self.inner.limits.probe_timeout),
            Lane::Place => (1, self.inner.limits.write_stall),
        };
        let permit = {
            let mut lanes = lock(&self.inner.lanes);
            // Only this map has it: no call runs or waits.
            lanes.retain(|_, s| Arc::strong_count(s) > 1);
            let key = (lane, root.to_owned());
            if lanes.len() >= MAX_LANES && !lanes.contains_key(&key) {
                return Err(StorageError::Stalled);
            }
            let semaphore = lanes
                .entry(key)
                .or_insert_with(|| Arc::new(Semaphore::new(permits)));
            Arc::clone(semaphore).acquire_owned()
        };
        let permit = tokio::time::timeout(timeout, permit).await;
        let Ok(Ok(permit)) = permit else {
            return Err(StorageError::Stalled);
        };

        /// Tells the thread that nobody waits for the result any more.
        struct Abandon(Arc<Ctl>);
        impl Drop for Abandon {
            fn drop(&mut self) {
                self.0.abandoned.store(true, Ordering::Relaxed);
            }
        }
        let ctl = Arc::new(Ctl {
            abandoned: AtomicBool::new(false),
            start: Instant::now(),
            touched: AtomicU64::new(0),
        });
        let waiting = Abandon(Arc::clone(&ctl));
        let storage = self.clone();
        let (tx, mut rx) = oneshot::channel();
        std::thread::Builder::new()
            .name("pids-storage".to_owned())
            .spawn(move || {
                let result = f(&storage, &ctl);
                drop(permit);
                let _ = tx.send(result);
            })
            .map_err(|e| StorageError::Failed(format!("Cannot start a storage thread: {e}")))?;
        loop {
            let end = waiting.0.touched() + timeout;
            tokio::select! {
                result = &mut rx => {
                    return result.unwrap_or_else(|_| {
                        Err(StorageError::Failed("A storage thread crashed.".to_owned()))
                    });
                }
                () = tokio::time::sleep_until(end.into()) => {
                    if waiting.0.touched() + timeout <= Instant::now() {
                        return Err(StorageError::Stalled);
                    }
                }
            }
        }
    }

    /// Checks that an initialized root is there. Reads only.
    pub async fn probe(&self, root: &str) -> Result<Space, StorageError> {
        let path = root.to_owned();
        self.bounded(Lane::Check, root, move |s, _| s.open_root(&path)?.space())
            .await
    }

    /// Validates a path for the settings: normalized, allowed and initialized.
    /// Returns the normalized path.
    pub async fn check_root(&self, raw: &str) -> Result<String, StorageError> {
        let root = normalize_root(raw)?;
        self.probe(&root).await?;
        Ok(root)
    }

    /// Looks at a folder and runs a write test in it.
    pub async fn test(&self, raw: &str) -> Result<StorageTest, StorageError> {
        let path = normalize_root(raw)?;
        self.bounded(Lane::Check, &path.clone(), move |s, ctl| {
            s.test_blocking(&path, ctl)
        })
        .await
    }

    /// Creates the marker file in an existing folder.
    pub async fn initialize(&self, raw: &str) -> Result<StorageTest, StorageError> {
        let path = normalize_root(raw)?;
        self.bounded(Lane::Check, &path.clone(), move |s, ctl| {
            s.initialize_blocking(&path, ctl)
        })
        .await
    }

    /// Puts the files of a job in their place. When the future is dropped, the thread
    /// stops before its next step.
    pub async fn place(&self, place: Place, files: Files) -> Result<(), StorageError> {
        self.bounded(Lane::Place, &place.root.clone(), move |s, ctl| {
            s.place_blocking(&place, &files, ctl)
        })
        .await
    }

    /// Opens the PDF of a job and gives its size; `None` when it is gone.
    pub async fn open_pdf(&self, place: Place) -> Result<Option<(File, u64)>, StorageError> {
        const WHAT: &str = "Cannot open the file";
        self.bounded(Lane::Read, &place.root.clone(), move |s, _| {
            check_name(&place.folder)?;
            check_name(&place.stem)?;
            let root = s.open_root(&place.root)?;
            s.hook(FsOp::Read, &place.stem).during(WHAT)?;
            let folder = match open_dir(&root.fd, &place.folder) {
                Err(e) if matches!(e.kind(), io::ErrorKind::NotFound) => return Ok(None),
                other => other.during(WHAT)?,
            };
            let Some(file) = open_file(&folder, &format!("{}.pdf", place.stem)).during(WHAT)?
            else {
                return Ok(None);
            };
            let size = file.metadata().during(WHAT)?.len();
            Ok(Some((file, size)))
        })
        .await
    }

    /// Reads one part of a file. The file goes to the thread and back, so that a hung
    /// storage keeps it there.
    pub async fn read_part(
        &self,
        root: &str,
        file: File,
        offset: u64,
        len: usize,
    ) -> Result<(File, Vec<u8>), StorageError> {
        self.bounded(Lane::Read, root, move |s, _| {
            const WHAT: &str = "Cannot read the file";
            s.hook(FsOp::Read, "part").during(WHAT)?;
            let mut data = vec![0; len];
            file.read_exact_at(&mut data, offset).during(WHAT)?;
            Ok((file, data))
        })
        .await
    }
}

/// Whether the file is already there, with the right content.
fn same_content(
    folder: &OwnedFd,
    name: &str,
    files: &Files,
    ctl: &Ctl,
) -> Result<bool, StorageError> {
    const WHAT: &str = "Cannot read the file that is already there";
    let Some(mut file) = open_file(folder, name).during(WHAT)? else {
        return Ok(false);
    };
    if file.metadata().during(WHAT)?.len() != files.size {
        return Ok(false);
    }
    let mut hash = Sha256::new();
    let mut buffer = vec![0; COPY_BUFFER];
    loop {
        ctl.check()?;
        match file.read(&mut buffer).during(WHAT)? {
            0 => return Ok(hex::encode(hash.finalize()) == files.sha256),
            n => hash.update(&buffer[..n]),
        }
    }
}

/// Removes what a crash left in the temporary folder. Errors do not matter.
fn remove_stale_parts(dir: &OwnedFd) {
    let Ok(entries) = Dir::read_from(dir) else {
        return;
    };
    let now = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    for entry in entries.flatten() {
        let Ok(name) = entry.file_name().to_str() else {
            continue;
        };
        let old = |s: Stat| {
            is_regular(&s) && (s.st_mtime as u64).saturating_add(STALE_PART.as_secs()) < now
        };
        if name.ends_with(".part") && stat_in(dir, name).ok().flatten().is_some_and(old) {
            let _ = remove(dir, name);
        }
    }
}

fn filesystem_name(magic: u32) -> (Option<&'static str>, bool) {
    match magic {
        0x6969 => (Some("nfs"), true),
        0xFF53_4D42 => (Some("cifs"), true),
        0xFE53_4D42 => (Some("smb"), true),
        0x00C3_6400 => (Some("ceph"), true),
        0x0102_1997 => (Some("9p"), true),
        0xEF53 => (Some("ext4"), false),
        0x5846_5342 => (Some("xfs"), false),
        0x9123_683E => (Some("btrfs"), false),
        0x2FC1_2FC1 => (Some("zfs"), false),
        0xF2F5_2010 => (Some("f2fs"), false),
        0x0102_1994 => (Some("tmpfs"), false),
        0x794C_7630 => (Some("overlay"), false),
        0x6573_5546 => (Some("fuse"), false),
        0x2011_BAB0 => (Some("exfat"), false),
        0x4D44 => (Some("vfat"), false),
        0x0187 => (Some("autofs"), false),
        _ => (None, false),
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::os::unix::fs::symlink;

    use super::*;

    const PDF: &[u8] = b"%PDF-1.5 content %%EOF";

    struct Setup {
        dir: tempfile::TempDir,
        storage: Storage,
        place: Place,
        files: Files,
    }

    impl Setup {
        fn new(marker: bool) -> Self {
            let dir = tempfile::tempdir().unwrap();
            let root = dir.path().join("papers");
            fs::create_dir(&root).unwrap();
            if marker {
                fs::write(root.join(MARKER), "").unwrap();
            }
            let pdf = dir.path().join("local.pdf");
            fs::write(&pdf, PDF).unwrap();
            let limits = Limits {
                reserve_bytes: 0,
                ..Limits::default()
            };
            Self {
                storage: Storage::new(vec![root.clone()], limits, None),
                place: Place {
                    root: root.to_str().unwrap().to_owned(),
                    folder: "2017".to_owned(),
                    stem: "A paper [x]".to_owned(),
                },
                files: Files {
                    job_id: "job-1".to_owned(),
                    pdf,
                    size: PDF.len() as u64,
                    sha256: hex::encode(Sha256::digest(PDF)),
                    bib: "@misc{x}".to_owned(),
                    json: "{}".to_owned(),
                },
                dir,
            }
        }

        fn root(&self) -> PathBuf {
            self.dir.path().join("papers")
        }

        async fn place(&self) -> Result<(), StorageError> {
            self.storage
                .place(self.place.clone(), self.files.clone())
                .await
        }
    }

    fn names(dir: &Path) -> Vec<String> {
        let mut names: Vec<_> = fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }

    #[tokio::test]
    async fn files_are_placed_and_replaced() {
        let s = Setup::new(true);
        s.place().await.unwrap();
        let year = s.root().join("2017");
        let all = ["A paper [x].bib", "A paper [x].json", "A paper [x].pdf"];
        assert_eq!(names(&year), all);
        let pdf = year.join(all[2]);
        assert_eq!(fs::read(&pdf).unwrap(), PDF);
        assert!(names(&s.root().join(TEMP_DIR)).is_empty());

        // The same content stays the same file, other content is replaced.
        use std::os::unix::fs::MetadataExt;
        let inode = || fs::metadata(&pdf).unwrap().ino();
        let before = inode();
        s.place().await.unwrap();
        assert_eq!(inode(), before);
        fs::write(&pdf, vec![b'x'; PDF.len()]).unwrap();
        s.place().await.unwrap();
        assert_eq!(fs::read(&pdf).unwrap(), PDF);
    }

    #[tokio::test]
    async fn nothing_is_written_without_the_marker() {
        let s = Setup::new(false);
        assert_eq!(s.place().await, Err(StorageError::NotInitialized));
        assert!(names(&s.root()).is_empty());
        // A link is no marker.
        symlink(&s.files.pdf, s.root().join(MARKER)).unwrap();
        assert_eq!(s.place().await, Err(StorageError::NotInitialized));
    }

    #[tokio::test]
    async fn links_below_the_root_are_not_followed() {
        let s = Setup::new(true);
        let outside = s.dir.path().join("outside");
        fs::create_dir(&outside).unwrap();
        symlink(&outside, s.root().join("2017")).unwrap();
        assert!(matches!(s.place().await, Err(StorageError::InvalidPath(_))));
        assert!(names(&outside).is_empty());
        fs::remove_file(s.root().join("2017")).unwrap();

        // A link with the name of the file is replaced, and its target stays.
        let target = outside.join("secret.pdf");
        fs::write(&target, "secret").unwrap();
        fs::create_dir(s.root().join("2017")).unwrap();
        let pdf = s.root().join("2017/A paper [x].pdf");
        symlink(&target, &pdf).unwrap();
        let open = || s.storage.open_pdf(s.place.clone());
        assert!(open().await.unwrap().is_none());
        s.place().await.unwrap();
        assert_eq!(fs::read_to_string(&target).unwrap(), "secret");
        let (file, size) = open().await.unwrap().unwrap();
        assert_eq!(size, PDF.len() as u64);
        let part = s.storage.read_part(&s.place.root, file, 1, 3).await;
        assert_eq!(part.unwrap().1, b"PDF");
    }

    #[tokio::test]
    async fn unsafe_names_and_changed_files_are_refused() {
        let mut s = Setup::new(true);
        for bad in ["..", "a/b", "", ".hidden", "a\nb"] {
            s.place.stem = bad.to_owned();
            assert!(matches!(s.place().await, Err(StorageError::InvalidPath(_))));
        }
        s.place.stem = "x".to_owned();
        s.files.sha256 = "0".repeat(64);
        assert!(matches!(s.place().await, Err(StorageError::Failed(_))));
        assert!(names(&s.root().join("2017")).is_empty());
        assert!(names(&s.root().join(TEMP_DIR)).is_empty());
    }

    #[tokio::test]
    async fn the_reserve_stays_free() {
        let mut s = Setup::new(true);
        let limits = Limits {
            reserve_bytes: u64::MAX,
            ..Limits::default()
        };
        s.storage = Storage::new(vec![s.root()], limits, None);
        assert!(matches!(s.place().await, Err(StorageError::NoSpace(_))));
    }

    #[tokio::test]
    async fn roots() {
        let s = Setup::new(false);
        let root = s.place.root.clone();
        let test = s.storage.test(&format!("{root}/./")).await.unwrap();
        assert!(test.exists && test.writable && !test.initialized);
        assert_eq!((test.path, test.message), (root.clone(), None));
        assert!(names(&s.root()).is_empty());
        assert!(s.storage.initialize(&root).await.unwrap().initialized);
        assert!(s.storage.check_root(&root).await.is_ok());

        let missing = s.storage.test(&format!("{root}/nothing")).await.unwrap();
        assert!(!missing.exists && missing.message.is_some());
        assert!(matches!(
            s.storage.initialize(&format!("{root}/nothing")).await,
            Err(StorageError::InvalidPath(_))
        ));
        for (bad, error) in [
            ("/etc", StorageError::NotAllowed),
            ("/nothing/here", StorageError::NotAllowed),
        ] {
            assert_eq!(s.storage.test(bad).await, Err(error));
        }
        for bad in ["relative", "", "/mnt/../etc"] {
            assert!(matches!(
                s.storage.test(bad).await,
                Err(StorageError::InvalidPath(_))
            ));
        }
        // A link in the root that leads out of it.
        symlink("/etc", s.root().join("out")).unwrap();
        let out = s.storage.test(&format!("{root}/out")).await;
        assert_eq!(out, Err(StorageError::NotAllowed));
    }

    #[tokio::test]
    async fn hung_calls_do_not_pile_up() {
        let s = Setup::new(true);
        let running = Arc::new(AtomicU64::new(0));
        let count = Arc::clone(&running);
        let hook: FsHook = Arc::new(move |_, _| {
            count.fetch_add(1, Ordering::Relaxed);
            std::thread::sleep(Duration::from_secs(2));
            Ok(())
        });
        let limits = Limits {
            probe_timeout: Duration::from_millis(30),
            ..Limits::default()
        };
        let storage = Storage::new(vec![s.root()], limits, Some(hook));
        for _ in 0..5 {
            assert_eq!(
                storage.probe(&s.place.root).await,
                Err(StorageError::Stalled)
            );
        }
        assert_eq!(running.load(Ordering::Relaxed), 1);
    }
}
