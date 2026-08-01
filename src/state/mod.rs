use std::{
    fs::{self, File, OpenOptions},
    io::Write,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use fs2::FileExt;
use serde::{Deserialize, Serialize};

use crate::{Error, Result, config};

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
        crate::platform::secure_dir(&self.dir)?;
        let path = self.dir.join("operation.lock");
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(path)?;
        file.lock_exclusive()?;
        Ok(OperationLock(file))
    }
    pub fn dir(&self) -> &Path {
        &self.dir
    }
}
impl StateStore for RepositoryStore {
    fn load(&self) -> Result<RepositoryState> {
        let path = self.dir.join("state.json");
        if !path.exists() {
            return Ok(RepositoryState {
                version: 1,
                sessions: vec![],
            });
        }
        let data = fs::read(&path)?;
        serde_json::from_slice(&data).map_err(|source| Error::State { path, source })
    }
    fn save(&self, state: &RepositoryState) -> Result<()> {
        crate::platform::secure_dir(&self.dir)?;
        let path = self.dir.join("state.json");
        let tmp = self.dir.join(format!(".state.{}.tmp", std::process::id()));
        let mut options = OpenOptions::new();
        options.write(true).create_new(true);
        let mut file = options.open(&tmp)?;
        crate::platform::secure_file(&tmp)?;
        serde_json::to_writer_pretty(&mut file, state)?;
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
    if bytes.len() % 2 != 0 {
        return Err(Error::Safety("invalid Windows path in state".into()));
    }
    let words = bytes
        .chunks_exact(2)
        .map(|b| u16::from_le_bytes([b[0], b[1]]))
        .collect::<Vec<_>>();
    Ok(PathBuf::from(std::ffi::OsString::from_wide(&words)))
}
