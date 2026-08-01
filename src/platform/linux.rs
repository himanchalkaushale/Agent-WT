use std::{fs, os::unix::fs::PermissionsExt, path::Path};

use nix::{
    sys::signal::{Signal, killpg},
    unistd::Pid,
};

use crate::{Error, Result};

pub struct NativePlatform;
impl super::PlatformPermissions for NativePlatform {
    fn secure_dir(path: &Path) -> Result<()> {
        fs::create_dir_all(path)?;
        fs::set_permissions(path, fs::Permissions::from_mode(0o700))?;
        Ok(())
    }
    fn secure_file(path: &Path) -> Result<()> {
        fs::set_permissions(path, fs::Permissions::from_mode(0o600))?;
        Ok(())
    }
}
impl super::ProcessController for NativePlatform {
    fn stop(pid: u32, identity: Option<u64>, _session_id: &str, force: bool) -> Result<()> {
        if let Some(expected) = identity {
            if process_identity(pid) != Some(expected) {
                return Err(Error::Safety(
                    "runner PID was reused; refusing to signal it".into(),
                ));
            }
        }
        killpg(
            Pid::from_raw(pid as i32),
            if force {
                Signal::SIGKILL
            } else {
                Signal::SIGTERM
            },
        )
        .map_err(|e| Error::Message(e.to_string()))?;
        Ok(())
    }
}
pub fn secure_dir(path: &Path) -> Result<()> {
    <NativePlatform as super::PlatformPermissions>::secure_dir(path)
}
pub fn secure_file(path: &Path) -> Result<()> {
    <NativePlatform as super::PlatformPermissions>::secure_file(path)
}
pub fn process_identity(pid: u32) -> Option<u64> {
    let s = fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    s.rsplit_once(')')?
        .1
        .split_whitespace()
        .nth(19)?
        .parse()
        .ok()
}
pub fn stop_process(pid: u32, identity: Option<u64>, session_id: &str, force: bool) -> Result<()> {
    <NativePlatform as super::ProcessController>::stop(pid, identity, session_id, force)
}
pub struct SessionProcessGuard;
pub fn configure_session_process(
    _child: &std::process::Child,
    _id: &str,
) -> Result<SessionProcessGuard> {
    Ok(SessionProcessGuard)
}
pub fn atomic_replace(source: &Path, destination: &Path) -> Result<()> {
    fs::rename(source, destination)?;
    Ok(())
}
pub fn canonicalize(path: &Path) -> Result<std::path::PathBuf> {
    Ok(path.canonicalize()?)
}
