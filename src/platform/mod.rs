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

pub fn ensure_parent(path: &Path) -> Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
        secure_dir(parent)?;
    }
    Ok(())
}
