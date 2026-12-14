//! The SerpApi key that is saved in the interface.
//!
//! It lives in one file, replaced as a whole, so that a crash leaves the old key or the
//! new one. Nothing here logs the content.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};

use axum::Json;
use axum::extract::State;
use rustix::fs::OFlags;
use serde::Deserialize;

use crate::api::{ApiError, ApiJson, AppState, ErrorCode};
use crate::config::Secret;
use crate::routes::{Settings, current_settings};
use crate::sources::SourceError;
use crate::sources::scholar::KeySource;

const FILE: &str = "serpapi_key";
const TEMP_FILE: &str = "serpapi_key.tmp";
const MAX_KEY_LEN: usize = 200;

/// A key without the white space around it; `None` when it cannot be one.
pub fn parse_key(raw: &str) -> Option<Secret> {
    let key = raw.trim();
    let ok = !key.is_empty()
        && key.len() <= MAX_KEY_LEN
        && key
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'));
    ok.then(|| Secret::new(key))
}

/// The file in the data folder.
///
/// Every function blocks. `save` and `remove` must run one after the other: see
/// [`crate::queue::Queue::run`].
#[derive(Debug, Clone)]
pub struct KeyFile {
    dir: PathBuf,
}

impl KeyFile {
    pub fn new(data_dir: &Path) -> Self {
        Self {
            dir: data_dir.to_owned(),
        }
    }

    /// The saved key. A bad file counts as no file, with a warning.
    pub fn load(&self) -> Option<Secret> {
        // A crash during `save` can leave it.
        let _ = fs::remove_file(self.dir.join(TEMP_FILE));
        let path = self.dir.join(FILE);
        let reason = match read(&path) {
            Ok(text) => match parse_key(&text) {
                Some(key) => return Some(key),
                None => "it has no valid key".to_owned(),
            },
            Err(e) if e.kind() == io::ErrorKind::NotFound => return None,
            Err(e) => e.kind().to_string(),
        };
        tracing::warn!("{} is ignored: {reason}", path.display());
        None
    }

    /// After an error the old key is still there.
    pub fn save(&self, key: &Secret) -> io::Result<()> {
        let temp = self.dir.join(TEMP_FILE);
        remove_if_there(&temp)?;
        let saved = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&temp)
            .and_then(|mut f| {
                f.write_all(format!("{}\n", key.expose()).as_bytes())?;
                f.sync_all()?;
                fs::rename(&temp, self.dir.join(FILE))
            });
        if saved.is_err() {
            let _ = fs::remove_file(&temp);
        }
        saved?;
        self.sync_dir();
        Ok(())
    }

    /// After an error the key is still there.
    pub fn remove(&self) -> io::Result<()> {
        remove_if_there(&self.dir.join(TEMP_FILE))?;
        remove_if_there(&self.dir.join(FILE))?;
        self.sync_dir();
        Ok(())
    }

    /// The change is made when this runs: a failure must not look like no change.
    fn sync_dir(&self) {
        if let Err(e) = File::open(&self.dir).and_then(|d| d.sync_all()) {
            tracing::warn!("cannot sync the data folder: {e}");
        }
    }
}

fn read(path: &Path) -> io::Result<String> {
    // Does not wait for the other end when the file is a pipe.
    let file = OpenOptions::new()
        .read(true)
        .custom_flags(OFlags::NONBLOCK.bits() as i32)
        .open(path)?;
    if !file.metadata()?.is_file() {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let mut text = String::new();
    file.take(4096).read_to_string(&mut text)?;
    Ok(text)
}

fn remove_if_there(path: &Path) -> io::Result<()> {
    match fs::remove_file(path) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

// ---- routes ----

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KeyBody {
    key: String,
}

pub async fn put_key(
    State(state): State<AppState>,
    ApiJson(body): ApiJson<KeyBody>,
) -> Result<Json<Settings>, ApiError> {
    let invalid = |message: &str| ApiError::new(ErrorCode::InvalidKey, message);
    let key = parse_key(&body.key).ok_or_else(|| invalid("This is not a SerpApi key."))?;
    let left = match state.scholar.check_key(&key).await {
        Err(SourceError::KeyRefused) => return Err(invalid("SerpApi does not accept this key.")),
        other => other?,
    };
    let me = state.clone();
    // One thread runs these calls, each one completely or not at all: the file and the
    // memory always get the same key.
    let save = move |_: &crate::queue::Queue| {
        me.key_file
            .save(&key)
            .map_err(|e| ApiError::internal(format!("cannot save the key: {e}")))?;
        me.scholar.set_key(Some((key, KeySource::Ui)), left);
        Ok(())
    };
    state.queue.run(save).await?;
    Ok(Json(current_settings(state).await?))
}

pub async fn delete_key(State(state): State<AppState>) -> Result<Json<Settings>, ApiError> {
    let me = state.clone();
    let remove = move |_: &crate::queue::Queue| {
        me.key_file
            .remove()
            .map_err(|e| ApiError::internal(format!("cannot remove the key: {e}")))?;
        let env = me.config.serpapi_key.clone();
        me.scholar.set_key(env.map(|k| (k, KeySource::Env)), None);
        Ok(())
    };
    state.queue.run(remove).await?;
    Ok(Json(current_settings(state).await?))
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::{PermissionsExt, symlink};

    use super::*;

    fn setup() -> (tempfile::TempDir, KeyFile, PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        let file = KeyFile::new(dir.path());
        let path = dir.path().join(FILE);
        (dir, file, path)
    }

    fn loaded(file: &KeyFile) -> Option<String> {
        file.load().map(|k| k.expose().to_owned())
    }

    #[test]
    fn key_rules() {
        for ok in ["abc123", " abc\n", "a-b_c", &"x".repeat(200)] {
            assert_eq!(parse_key(ok).unwrap().expose(), ok.trim());
        }
        for bad in ["", "  ", "a b", "a\nb", "a&b", "é", &"x".repeat(201)] {
            assert!(parse_key(bad).is_none(), "{bad:?}");
        }
    }

    #[test]
    fn save_load_and_remove() {
        let (dir, file, path) = setup();
        assert_eq!(loaded(&file), None);
        // The old file is open to all, the new one must not be.
        fs::write(&path, "old").unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o666)).unwrap();
        for key in ["one", "two"] {
            file.save(&Secret::new(key)).unwrap();
            assert_eq!(loaded(&file).as_deref(), Some(key));
        }
        let mode = fs::metadata(&path).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
        file.remove().unwrap();
        file.remove().unwrap();
        assert_eq!(loaded(&file), None);
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 0);
    }

    #[test]
    fn a_crash_or_a_failed_save_keeps_the_old_key() {
        let (dir, file, path) = setup();
        file.save(&Secret::new("old")).unwrap();
        let temp = dir.path().join(TEMP_FILE);
        fs::write(&temp, "ne").unwrap();
        assert_eq!(loaded(&file).as_deref(), Some("old"));
        assert!(!temp.exists());
        fs::remove_file(&path).unwrap();
        // A rename to a folder fails.
        fs::create_dir(&path).unwrap();
        assert!(file.save(&Secret::new("new")).is_err());
        assert!(!temp.exists());
    }

    #[test]
    fn a_bad_file_counts_as_none() {
        let (dir, file, path) = setup();
        for bad in [&b""[..], b"two words\n", b"\xff\xfe", &[b'x'; 100_000]] {
            fs::write(&path, bad).unwrap();
            assert_eq!(loaded(&file), None);
        }
        fs::remove_file(&path).unwrap();
        symlink(dir.path().join("nothing"), &path).unwrap();
        assert_eq!(loaded(&file), None);
        fs::remove_file(&path).unwrap();
        // A pipe must not block the start.
        let mode = rustix::fs::Mode::from_raw_mode(0o600);
        let fifo = rustix::fs::FileType::Fifo;
        rustix::fs::mknodat(rustix::fs::CWD, &path, fifo, mode, 0).unwrap();
        assert_eq!(loaded(&file), None);
    }
}
