use std::{fs, path::Path};

use crate::Result;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
pub use linux::*;
#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use windows::*;
#[cfg(not(any(target_os = "linux", windows)))]
compile_error!("agentwt v1 supports only Linux and Windows");

pub trait PlatformPermissions {
    fn secure_dir(path: &Path) -> Result<()>;
    fn secure_file(path: &Path) -> Result<()>;
}
pub trait ProcessController {
    fn stop(pid: u32, identity: Option<u64>, session_id: &str, force: bool) -> Result<()>;
}

/// Creates a directory that agentwt owns, applying restrictive permissions.
///
/// Only use this for directories agentwt created itself (state, worktree
/// containers). Never point it at a directory the user already owns: on
/// Windows it strips ACL inheritance, and on Unix it forces mode 0700.
pub fn ensure_private_dir(path: &Path) -> Result<()> {
    fs::create_dir_all(path)?;
    secure_dir(path)
}

/// Creates a directory without changing its permissions.
///
/// Use this for user-owned locations such as a repository root, where
/// rewriting the ACL or mode would break the user's own access.
pub fn ensure_dir(path: &Path) -> Result<()> {
    fs::create_dir_all(path)?;
    Ok(())
}

pub fn ensure_parent(path: &Path) -> Result<()> {
    if let Some(parent) = path.parent() {
        ensure_dir(parent)?;
    }
    Ok(())
}
