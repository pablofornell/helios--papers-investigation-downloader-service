//! SQLite persistence: settings and jobs.
//!
//! One connection behind a mutex. Every method locks, runs and unlocks before
//! returning, so the lock can never be held across an `.await`. The database
//! must live on local disk (WAL does not work over NFS).
//!
//! Any method can block for seconds on a busy disk: never call one on an async
//! thread that serves requests (see `Queue::run`).

use std::fs::{self, OpenOptions, Permissions};
use std::io;
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use rusqlite::types::{FromSql, FromSqlError, FromSqlResult, ToSql, ToSqlOutput, ValueRef};
use rusqlite::{Connection, OptionalExtension, Row, Transaction, params};
use serde::Serialize;
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

use crate::paper::Paper;
use crate::storage::Place;

const KEY_PAPER_PATH: &str = "paper_path";
const KEY_PAUSED: &str = "queue_paused";

/// Each entry upgrades the schema by one `user_version`. Never edit an entry
/// that has shipped; append a new one.
const MIGRATIONS: &[&str] = &["
    CREATE TABLE settings (
        key   TEXT PRIMARY KEY NOT NULL,
        value TEXT NOT NULL
    ) WITHOUT ROWID;

    CREATE TABLE jobs (
        seq           INTEGER PRIMARY KEY AUTOINCREMENT,
        id            TEXT NOT NULL UNIQUE,
        paper_key     TEXT NOT NULL,
        paper         TEXT NOT NULL,
        root          TEXT NOT NULL,
        folder        TEXT NOT NULL,
        stem          TEXT NOT NULL,
        state         TEXT NOT NULL DEFAULT 'queued'
            CHECK (state IN ('queued','running','done','failed','cancelled')),
        error_code    TEXT,
        error_message TEXT,
        total_bytes   INTEGER,
        done_bytes    INTEGER NOT NULL DEFAULT 0,
        attempts      INTEGER NOT NULL DEFAULT 0,
        sha256        TEXT,
        verified      TEXT CHECK (verified IS NULL OR verified IN ('size','format')),
        created_at    TEXT NOT NULL,
        started_at    TEXT,
        finished_at   TEXT
    );

    -- A paper is downloaded once. Only a cancelled job lets another one in.
    CREATE UNIQUE INDEX jobs_one_per_paper ON jobs (paper_key) WHERE state <> 'cancelled';
    CREATE INDEX jobs_by_state ON jobs (state);
    "];

#[derive(Debug, thiserror::Error)]
pub enum DbError {
    #[error("database error: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("cannot make the database private: {0}")]
    Private(#[from] io::Error),
    #[error("cannot store a paper: {0}")]
    Paper(#[from] serde_json::Error),
    #[error("database schema version {found} is newer than this build supports ({supported})")]
    TooNew { found: u32, supported: u32 },
}

/// Declares a string-backed enum stored as TEXT and serialized as the same text.
macro_rules! text_enum {
    ($(#[$meta:meta])* $name:ident { $($variant:ident => $text:literal),+ $(,)? }) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
        pub enum $name {
            $(#[serde(rename = $text)] $variant,)+
        }

        impl $name {
            pub fn as_str(self) -> &'static str {
                match self { $(Self::$variant => $text),+ }
            }
        }

        impl ToSql for $name {
            fn to_sql(&self) -> rusqlite::Result<ToSqlOutput<'_>> {
                Ok(ToSqlOutput::from(self.as_str()))
            }
        }

        impl FromSql for $name {
            fn column_result(value: ValueRef<'_>) -> FromSqlResult<Self> {
                match value.as_str()? {
                    $($text => Ok(Self::$variant),)+
                    _ => Err(FromSqlError::InvalidType),
                }
            }
        }
    };
}

text_enum!(JobState {
    Queued => "queued",
    Running => "running",
    Done => "done",
    Failed => "failed",
    Cancelled => "cancelled",
});

text_enum!(
    /// What was checked of a finished download.
    Verified {
        Size => "size",
        Format => "format",
    }
);

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct JobError {
    pub code: &'static str,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JobRow {
    pub id: String,
    pub paper: Paper,
    pub place: Place,
    pub state: JobState,
    pub error: Option<(String, String)>,
    pub total_bytes: Option<u64>,
    pub done_bytes: u64,
    pub attempts: u32,
    pub sha256: Option<String>,
    pub verified: Option<Verified>,
    pub created_at: String,
    pub started_at: Option<String>,
    pub finished_at: Option<String>,
}

#[derive(Debug, Clone)]
pub struct NewJob {
    pub id: String,
    pub paper: Paper,
    pub place: Place,
}

/// How a run of a job ended.
#[derive(Debug, Clone)]
pub struct Ending {
    pub state: JobState,
    pub error: Option<JobError>,
    pub total_bytes: Option<u64>,
    pub done_bytes: u64,
    pub attempts: u32,
    pub sha256: Option<String>,
    pub verified: Option<Verified>,
}

/// What a change of a job did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Change {
    Done,
    /// The job is in another state, or it does not exist.
    Refused,
    /// Another job has the same paper.
    Duplicate,
}

fn rfc3339(time: OffsetDateTime) -> String {
    time.replace_nanosecond(0)
        .unwrap_or(time)
        .format(&Rfc3339)
        .unwrap_or_else(|_| "1970-01-01T00:00:00Z".to_owned())
}

/// Current time as an RFC 3339 UTC string with second precision.
pub fn now_rfc3339() -> String {
    rfc3339(OffsetDateTime::now_utc())
}

/// The time after `wait`, rounded up to the next second.
pub fn rfc3339_in(wait: std::time::Duration) -> String {
    rfc3339(OffsetDateTime::now_utc() + wait + std::time::Duration::from_millis(999))
}

const JOB_SELECT: &str = "
    SELECT id, paper, root, folder, stem, state, error_code, error_message, total_bytes,
           done_bytes, attempts, sha256, verified, created_at, started_at, finished_at
    FROM jobs";

fn job_from_row(row: &Row<'_>) -> rusqlite::Result<JobRow> {
    let paper: String = row.get(1)?;
    let paper = serde_json::from_str(&paper).map_err(|e| {
        rusqlite::Error::FromSqlConversionFailure(1, rusqlite::types::Type::Text, Box::new(e))
    })?;
    let code: Option<String> = row.get(6)?;
    let message: Option<String> = row.get(7)?;
    let unsigned = |n: i64| u64::try_from(n).unwrap_or(0);
    Ok(JobRow {
        id: row.get(0)?,
        paper,
        place: Place {
            root: row.get(2)?,
            folder: row.get(3)?,
            stem: row.get(4)?,
        },
        state: row.get(5)?,
        error: code.map(|code| (code, message.unwrap_or_default())),
        total_bytes: row.get::<_, Option<i64>>(8)?.map(unsigned),
        done_bytes: unsigned(row.get(9)?),
        attempts: row.get(10)?,
        sha256: row.get(11)?,
        verified: row.get(12)?,
        created_at: row.get(13)?,
        started_at: row.get(14)?,
        finished_at: row.get(15)?,
    })
}

fn is_duplicate(e: &rusqlite::Error) -> bool {
    matches!(
        e,
        rusqlite::Error::SqliteFailure(err, Some(msg))
            if err.extended_code == rusqlite::ffi::SQLITE_CONSTRAINT_UNIQUE
                && msg.contains("jobs.paper_key")
    )
}

/// Runs inside every database call, while the database is locked. May block, like
/// a slow disk.
pub type DbHook = Arc<dyn Fn() + Send + Sync>;

/// Shared database handle. Clone it freely.
#[derive(Clone)]
pub struct Db {
    conn: Arc<Mutex<Connection>>,
    hook: Option<DbHook>,
}

impl Db {
    /// Opens (creating if needed) the database and migrates it to the latest schema.
    pub fn open(path: &Path) -> Result<Self, DbError> {
        Self::open_with(path, None)
    }

    /// Like [`Db::open`], with a hook for tests.
    pub fn open_with(path: &Path, hook: Option<DbHook>) -> Result<Self, DbError> {
        make_private(path)?;
        let mut conn = Connection::open(path)?;
        conn.busy_timeout(std::time::Duration::from_secs(5))?;
        // journal_mode returns a row, so it cannot go through execute.
        conn.query_row("PRAGMA journal_mode = WAL", [], |r| r.get::<_, String>(0))?;
        conn.pragma_update(None, "synchronous", "NORMAL")?;
        migrate(&mut conn)?;
        Ok(Self {
            conn: Arc::new(Mutex::new(conn)),
            hook,
        })
    }

    fn lock(&self) -> MutexGuard<'_, Connection> {
        // A panic while holding the lock leaves SQLite itself consistent
        // (open transactions roll back on drop), so carry on.
        let conn = self.conn.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(hook) = &self.hook {
            hook();
        }
        conn
    }

    // ---- settings ----

    fn get_setting(&self, key: &str) -> Result<Option<String>, DbError> {
        Ok(self
            .lock()
            .query_row("SELECT value FROM settings WHERE key = ?1", [key], |r| {
                r.get(0)
            })
            .optional()?)
    }

    fn put_setting(&self, key: &str, value: &str) -> Result<(), DbError> {
        self.lock().execute(
            "INSERT INTO settings (key, value) VALUES (?1, ?2)
             ON CONFLICT (key) DO UPDATE SET value = excluded.value",
            params![key, value],
        )?;
        Ok(())
    }

    /// The configured paper folder; `None` until the first configuration.
    pub fn paper_path(&self) -> Result<Option<String>, DbError> {
        self.get_setting(KEY_PAPER_PATH)
    }

    pub fn set_paper_path(&self, path: &str) -> Result<(), DbError> {
        self.put_setting(KEY_PAPER_PATH, path)
    }

    pub fn paused(&self) -> Result<bool, DbError> {
        Ok(self.get_setting(KEY_PAUSED)?.as_deref() == Some("1"))
    }

    pub fn set_paused(&self, paused: bool) -> Result<(), DbError> {
        self.put_setting(KEY_PAUSED, if paused { "1" } else { "0" })
    }

    // ---- jobs ----

    /// Inserts queued jobs, all in one transaction. For a paper that has a job already,
    /// the result has the id of that job instead.
    pub fn insert_jobs(&self, jobs: &[NewJob]) -> Result<Vec<Result<(), String>>, DbError> {
        let mut conn = self.lock();
        let tx = conn.transaction()?;
        let now = now_rfc3339();
        let mut results = Vec::with_capacity(jobs.len());
        for job in jobs {
            let there = tx
                .query_row(
                    "SELECT id FROM jobs WHERE paper_key = ?1 AND state <> 'cancelled'",
                    [&job.paper.key],
                    |r| r.get(0),
                )
                .optional()?;
            if let Some(id) = there {
                results.push(Err(id));
                continue;
            }
            insert(&tx, job, &now)?;
            results.push(Ok(()));
        }
        tx.commit()?;
        Ok(results)
    }

    pub fn get_job(&self, id: &str) -> Result<Option<JobRow>, DbError> {
        Ok(self
            .lock()
            .query_row(&format!("{JOB_SELECT} WHERE id = ?1"), [id], job_from_row)
            .optional()?)
    }

    /// All jobs, oldest first.
    pub fn list_jobs(&self) -> Result<Vec<JobRow>, DbError> {
        let conn = self.lock();
        let mut stmt = conn.prepare(&format!("{JOB_SELECT} ORDER BY seq"))?;
        let rows = stmt.query_map([], job_from_row)?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// The oldest queued job.
    pub fn next_queued(&self) -> Result<Option<JobRow>, DbError> {
        Ok(self
            .lock()
            .query_row(
                &format!("{JOB_SELECT} WHERE state = 'queued' ORDER BY seq LIMIT 1"),
                [],
                job_from_row,
            )
            .optional()?)
    }

    /// queued -> running. Like all changes below, only from the expected state, so that a
    /// late worker cannot overwrite a cancel of the user.
    pub fn start_job(&self, id: &str) -> Result<bool, DbError> {
        let n = self.lock().execute(
            "UPDATE jobs SET state = 'running', started_at = ?2
             WHERE id = ?1 AND state = 'queued'",
            params![id, now_rfc3339()],
        )?;
        Ok(n > 0)
    }

    /// running -> done, failed, or queued again.
    pub fn end_job(&self, id: &str, end: &Ending) -> Result<bool, DbError> {
        let signed = |n: u64| i64::try_from(n).unwrap_or(i64::MAX);
        let finished = (end.state != JobState::Queued).then(now_rfc3339);
        let n = self.lock().execute(
            "UPDATE jobs SET state = ?2, error_code = ?3, error_message = ?4, total_bytes = ?5,
                 done_bytes = ?6, attempts = ?7, sha256 = ?8, verified = ?9, finished_at = ?10
             WHERE id = ?1 AND state = 'running'",
            params![
                id,
                end.state,
                end.error.as_ref().map(|e| e.code),
                end.error.as_ref().map(|e| &e.message),
                end.total_bytes.map(signed),
                signed(end.done_bytes),
                end.attempts,
                end.sha256,
                end.verified,
                finished
            ],
        )?;
        Ok(n > 0)
    }

    /// queued or running -> cancelled.
    pub fn cancel_job(&self, id: &str) -> Result<bool, DbError> {
        let n = self.lock().execute(
            "UPDATE jobs SET state = 'cancelled', finished_at = ?2
             WHERE id = ?1 AND state IN ('queued','running')",
            params![id, now_rfc3339()],
        )?;
        Ok(n > 0)
    }

    /// failed or cancelled -> queued, as if it were new: also in the current paper folder.
    pub fn retry_job(&self, id: &str) -> Result<Change, DbError> {
        let changed = self.lock().execute(
            "UPDATE jobs SET state = 'queued', error_code = NULL, error_message = NULL,
                 total_bytes = NULL, done_bytes = 0, attempts = 0, started_at = NULL,
                 finished_at = NULL,
                 root = COALESCE((SELECT value FROM settings WHERE key = ?2), root)
             WHERE id = ?1 AND state IN ('failed','cancelled')",
            [id, KEY_PAPER_PATH],
        );
        match changed {
            Ok(0) => Ok(Change::Refused),
            Ok(_) => Ok(Change::Done),
            Err(e) if is_duplicate(&e) => Ok(Change::Duplicate),
            Err(e) => Err(e.into()),
        }
    }

    /// Deletes a done, failed or cancelled job.
    pub fn delete_job(&self, id: &str) -> Result<bool, DbError> {
        let n = self.lock().execute(
            "DELETE FROM jobs WHERE id = ?1 AND state IN ('done','failed','cancelled')",
            [id],
        )?;
        Ok(n > 0)
    }

    /// Crash recovery: every running job goes back to the queue.
    pub fn reset_running(&self) -> Result<usize, DbError> {
        Ok(self.lock().execute(
            "UPDATE jobs SET state = 'queued', started_at = NULL WHERE state = 'running'",
            [],
        )?)
    }
}

fn insert(tx: &Transaction<'_>, job: &NewJob, now: &str) -> Result<(), DbError> {
    tx.execute(
        "INSERT INTO jobs (id, paper_key, paper, root, folder, stem, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![
            job.id,
            job.paper.key,
            serde_json::to_string(&job.paper)?,
            job.place.root,
            job.place.folder,
            job.place.stem,
            now
        ],
    )?;
    Ok(())
}

/// Makes the database readable by its owner only, before SQLite writes to it. SQLite
/// gives its other files (`-wal`, `-shm`) the same mode.
fn make_private(path: &Path) -> io::Result<()> {
    OpenOptions::new()
        .create(true)
        .append(true)
        .mode(0o600)
        .open(path)?;
    fs::set_permissions(path, Permissions::from_mode(0o600))
}

fn migrate(conn: &mut Connection) -> Result<(), DbError> {
    let found: u32 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    let supported = MIGRATIONS.len() as u32;
    if found > supported {
        return Err(DbError::TooNew { found, supported });
    }
    for (i, sql) in MIGRATIONS.iter().enumerate().skip(found as usize) {
        let tx = conn.transaction()?;
        tx.execute_batch(sql)?;
        tx.pragma_update(None, "user_version", i as u32 + 1)?;
        tx.commit()?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use url::Url;

    use super::*;

    fn job(n: u32) -> NewJob {
        let url = Url::parse(&format!("https://example.org/{n}.pdf")).unwrap();
        NewJob {
            id: uuid::Uuid::new_v4().to_string(),
            paper: Paper::web(&url, format!("Paper {n}")),
            place: Place {
                root: "/mnt".to_owned(),
                folder: "2020".to_owned(),
                stem: format!("{n}"),
            },
        }
    }

    fn open() -> (tempfile::TempDir, Db) {
        let dir = tempfile::tempdir().unwrap();
        let db = Db::open(&dir.path().join("x.db")).unwrap();
        (dir, db)
    }

    #[test]
    fn one_job_per_paper() {
        let (_dir, db) = open();
        let (a, again, b) = (job(1), job(1), job(2));
        let inserted = db.insert_jobs(&[a.clone(), again.clone(), b]).unwrap();
        assert_eq!(inserted, [Ok(()), Err(a.id.clone()), Ok(())]);
        // A cancelled job lets the next one in, but cannot come back itself.
        assert!(db.cancel_job(&a.id).unwrap());
        assert_eq!(
            db.insert_jobs(std::slice::from_ref(&again)).unwrap(),
            [Ok(())]
        );
        assert_eq!(db.retry_job(&a.id).unwrap(), Change::Duplicate);
        assert!(db.cancel_job(&again.id).unwrap());
        assert_eq!(db.retry_job(&a.id).unwrap(), Change::Done);
        assert_eq!(db.next_queued().unwrap().unwrap().id, a.id);
    }

    #[test]
    fn changes_only_from_the_expected_state() {
        let (_dir, db) = open();
        let a = job(1);
        db.insert_jobs(std::slice::from_ref(&a)).unwrap();
        let end = Ending {
            state: JobState::Done,
            error: None,
            total_bytes: Some(5),
            done_bytes: 5,
            attempts: 1,
            sha256: Some("x".to_owned()),
            verified: Some(Verified::Size),
        };
        assert!(!db.end_job(&a.id, &end).unwrap());
        assert!(!db.delete_job(&a.id).unwrap());
        assert!(db.start_job(&a.id).unwrap() && !db.start_job(&a.id).unwrap());
        assert_eq!(db.reset_running().unwrap(), 1);
        assert!(db.start_job(&a.id).unwrap());
        assert!(db.cancel_job(&a.id).unwrap());
        assert!(!db.end_job(&a.id, &end).unwrap());
        assert_eq!(
            db.get_job(&a.id).unwrap().unwrap().state,
            JobState::Cancelled
        );
        assert!(db.delete_job(&a.id).unwrap());
        assert_eq!(db.retry_job(&a.id).unwrap(), Change::Refused);
    }

    #[test]
    fn the_file_is_private_and_newer_schemas_are_refused() {
        let (dir, db) = open();
        let path = dir.path().join("x.db");
        let mode = fs::metadata(&path).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
        assert!(!db.paused().unwrap() && db.paper_path().unwrap().is_none());
        db.lock().pragma_update(None, "user_version", 99).unwrap();
        drop(db);
        assert!(matches!(
            Db::open(&path),
            Err(DbError::TooNew { found: 99, .. })
        ));
    }
}
