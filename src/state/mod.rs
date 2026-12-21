use std::{
    fs::{self, File, OpenOptions},
    io::Write,
    path::{Path, PathBuf},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use fs2::FileExt;
use serde::{Deserialize, Serialize};

use crate::{Error, Result, config};

/// Current on-disk state schema. Bump this whenever `SessionRecord` or
/// `RepositoryState` changes shape and add a branch to `migrate_state`.
pub const STATE_VERSION: u32 = 2;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct NativePath {
    pub platform: String,
    pub bytes: Vec<u8>,
}

impl NativePath {
    pub fn new(path: &Path) -> Self {
        Self {
            platform: std::env::consts::OS.into(),
            bytes: path_bytes(path),
        }
    }
    pub fn to_path(&self) -> Result<PathBuf> {
        if self.platform != std::env::consts::OS {
            return Err(Error::Safety(format!(
                "state path belongs to {}, not {}",
                self.platform,
                std::env::consts::OS
            )));
        }
        bytes_path(&self.bytes)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionRecord {
    pub id: String,
    pub slug: String,
    pub path: NativePath,
    pub branch: String,
    pub base_branch: String,
    pub remote: String,
    pub base_commit: String,
    pub platform: String,
    pub agent: String,
    #[serde(default)]
    pub agent_args: Vec<String>,
    #[serde(default)]
    pub prompt: Option<String>,
    #[serde(default)]
    pub terminal: Option<String>,
    pub created_at: u64,
    pub last_sync_at: Option<u64>,
    pub runner_pid: Option<u32>,
    pub process_identity: Option<u64>,
    pub migrated_paths: Vec<NativePath>,
    pub last_result: String,
}

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub struct RepositoryState {
    pub version: u32,
    pub sessions: Vec<SessionRecord>,
}

pub trait StateStore {
    fn load(&self) -> Result<RepositoryState>;
    fn save(&self, state: &RepositoryState) -> Result<()>;
}

pub struct RepositoryStore {
    dir: PathBuf,
}
impl RepositoryStore {
    pub fn new(common_dir: &Path) -> Result<Self> {
        let canonical = crate::platform::canonicalize(common_dir)?;
        let id = blake3::hash(&path_bytes(&canonical)).to_hex().to_string();
        Ok(Self {
            dir: config::state_root()?.join("repos").join(&id[..24]),
        })
    }
    pub fn lock(&self) -> Result<OperationLock> {
        self.lock_with_timeout(Duration::from_secs(30))
    }

    pub fn lock_with_timeout(&self, timeout: Duration) -> Result<OperationLock> {
        crate::platform::secure_dir(&self.dir)?;
        self.lock_file(&self.dir.join("operation.lock"), timeout, "repository")
    }

    /// Serializes work on one session name. `start` holds this across the long
    /// `git worktree add` and migration steps so the repository lock is only
    /// held for short state reads and writes.
    pub fn name_lock(&self, name: &str, timeout: Duration) -> Result<OperationLock> {
        let dir = self.dir.join("locks");
        crate::platform::secure_dir(&dir)?;
        let key = if cfg!(windows) {
            name.to_lowercase()
        } else {
            name.to_owned()
        };
        let id = blake3::hash(key.as_bytes()).to_hex()[..16].to_string();
        self.lock_file(
            &dir.join(format!("name-{id}.lock")),
            timeout,
            "session name",
        )
    }

    /// Serializes the supervised runner for one session. Returns `None` when
    /// another runner already holds the lock.
    pub fn try_session_lock(&self, id: &str) -> Result<Option<OperationLock>> {
        let dir = self.dir.join("sessions");
        crate::platform::secure_dir(&dir)?;
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(dir.join(format!("{id}.lock")))?;
        match file.try_lock_exclusive() {
            Ok(()) => Ok(Some(OperationLock(file))),
            Err(error) if is_lock_contention(&error) => Ok(None),
            Err(error) => Err(error.into()),
        }
    }

    fn lock_file(&self, path: &Path, timeout: Duration, kind: &str) -> Result<OperationLock> {
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(path)?;
        let start = Instant::now();
        loop {
            match file.try_lock_exclusive() {
                Ok(()) => return Ok(OperationLock(file)),
                Err(error) if is_lock_contention(&error) => {
                    if start.elapsed() >= timeout {
                        return Err(Error::LockTimeout(kind.into()));
                    }
                    std::thread::sleep(Duration::from_millis(50));
                }
                Err(error) => return Err(error.into()),
            }
        }
    }
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// Directory that holds supervisor logs for this repository.
    pub fn logs_dir(&self) -> PathBuf {
        self.dir.join("logs")
    }

    /// Log file for one session. The directory is created on demand.
    pub fn log_path(&self, id: &str) -> Result<PathBuf> {
        let dir = self.logs_dir();
        crate::platform::secure_dir(&dir)?;
        Ok(dir.join(format!("{id}.log")))
    }
}
impl StateStore for RepositoryStore {
    fn load(&self) -> Result<RepositoryState> {
        let path = self.dir.join("state.json");
        if !path.exists() {
            return Ok(RepositoryState {
                version: STATE_VERSION,
                sessions: vec![],
            });
        }
        let data = fs::read(&path)?;
        let mut value: serde_json::Value =
            serde_json::from_slice(&data).map_err(|source| Error::State {
                path: path.clone(),
                source,
            })?;
        let version = value.get("version").and_then(|v| v.as_u64()).unwrap_or(0) as u32;
        if version > STATE_VERSION {
            return Err(Error::StateVersion { path, version });
        }
        if version < STATE_VERSION {
            migrate_state(&mut value);
        }
        let mut state: RepositoryState =
            serde_json::from_value(value).map_err(|source| Error::State { path, source })?;
        state.version = STATE_VERSION;
        Ok(state)
    }
    fn save(&self, state: &RepositoryState) -> Result<()> {
        crate::platform::secure_dir(&self.dir)?;
        let path = self.dir.join("state.json");
        let tmp = self.dir.join(format!(".state.{}.tmp", std::process::id()));
        // Saves are serialized by the repository lock, so a leftover temp file
        // can only be from a crashed process. Remove it before create_new.
        let _ = fs::remove_file(&tmp);
        let mut options = OpenOptions::new();
        options.write(true).create_new(true);
        let mut file = options.open(&tmp)?;
        crate::platform::secure_file(&tmp)?;
        let mut value = serde_json::to_value(state)?;
        if let Some(object) = value.as_object_mut() {
            object.insert("version".into(), serde_json::Value::from(STATE_VERSION));
        }
        serde_json::to_writer_pretty(&mut file, &value)?;
        file.write_all(b"\n")?;
        file.flush()?;
        file.sync_all()?;
        crate::platform::atomic_replace(&tmp, &path)?;
        if let Ok(dir) = File::open(&self.dir) {
            let _ = dir.sync_all();
        }
        Ok(())
    }
}

pub struct OperationLock(File);
impl Drop for OperationLock {
    fn drop(&mut self) {
        let _ = FileExt::unlock(&self.0);
    }
}

/// Upgrades older state documents in place. Missing fields are also covered by
/// `#[serde(default)]`, but doing it here keeps the on-disk shape explicit and
/// gives future versions a single place to add real transformations.
fn migrate_state(value: &mut serde_json::Value) {
    if let Some(sessions) = value.get_mut("sessions").and_then(|v| v.as_array_mut()) {
        for session in sessions {
            if let Some(object) = session.as_object_mut() {
                object
                    .entry("agent_args")
                    .or_insert_with(|| serde_json::Value::Array(Vec::new()));
                object.entry("terminal").or_insert(serde_json::Value::Null);
            }
        }
    }
    if let Some(object) = value.as_object_mut() {
        object.insert("version".into(), serde_json::Value::from(STATE_VERSION));
    }
}

/// True when a failed `try_lock_exclusive` means "someone else holds it".
///
/// Unix reports `WouldBlock`. Windows reports `ERROR_LOCK_VIOLATION` as a raw
/// OS error (33) that does not map to `WouldBlock`, so a plain
/// `ErrorKind::WouldBlock` check silently turns ordinary lock contention into
/// a hard I/O error.
fn is_lock_contention(error: &std::io::Error) -> bool {
    #[cfg(windows)]
    {
        const ERROR_LOCK_VIOLATION: i32 = 33;
        const ERROR_SHARING_VIOLATION: i32 = 32;
        const ERROR_IO_PENDING: i32 = 997;
        error.kind() == std::io::ErrorKind::WouldBlock
            || matches!(
                error.raw_os_error(),
                Some(ERROR_LOCK_VIOLATION) | Some(ERROR_SHARING_VIOLATION) | Some(ERROR_IO_PENDING)
            )
    }
    #[cfg(not(windows))]
    {
        error.kind() == std::io::ErrorKind::WouldBlock
    }
}

pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

#[cfg(unix)]
fn path_bytes(path: &Path) -> Vec<u8> {
    use std::os::unix::ffi::OsStrExt;
    path.as_os_str().as_bytes().to_vec()
}
#[cfg(windows)]
fn path_bytes(path: &Path) -> Vec<u8> {
    use std::os::windows::ffi::OsStrExt;
    path.as_os_str()
        .encode_wide()
        .flat_map(u16::to_le_bytes)
        .collect()
}
#[cfg(unix)]
fn bytes_path(bytes: &[u8]) -> Result<PathBuf> {
    use std::os::unix::ffi::OsStringExt;
    Ok(PathBuf::from(std::ffi::OsString::from_vec(bytes.to_vec())))
}
#[cfg(windows)]
fn bytes_path(bytes: &[u8]) -> Result<PathBuf> {
    use std::os::windows::ffi::OsStringExt;
    if !bytes.len().is_multiple_of(2) {
        return Err(Error::Safety("invalid Windows path in state".into()));
    }
    let words = bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|b| u16::from_le_bytes(*b))
        .collect::<Vec<_>>();
    Ok(PathBuf::from(std::ffi::OsString::from_wide(&words)))
}
