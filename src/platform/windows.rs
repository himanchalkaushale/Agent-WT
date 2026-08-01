use std::{fs, path::Path};

use crate::{Error, Result};

pub struct NativePlatform;
impl super::PlatformPermissions for NativePlatform {
    fn secure_dir(path: &Path) -> Result<()> {
        fs::create_dir_all(path)?;
        restrict_acl(path)
    }
    fn secure_file(path: &Path) -> Result<()> {
        restrict_acl(path)
    }
}
impl super::ProcessController for NativePlatform {
    fn stop(pid: u32, identity: Option<u64>, session_id: &str, force: bool) -> Result<()> {
        use windows_sys::Win32::{
            Foundation::CloseHandle,
            System::Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION},
        };
        if let Some(expected) = identity {
            if process_identity(pid) != Some(expected) {
                return Err(Error::Safety(
                    "runner PID was reused; refusing to terminate it".into(),
                ));
            }
        }
        unsafe {
            let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if h.is_null() {
                return Err(std::io::Error::last_os_error().into());
            }
            CloseHandle(h);
        }
        send_control(session_id, if force { b'F' } else { b'G' })
    }
}
fn restrict_acl(path: &Path) -> Result<()> {
    let status = std::process::Command::new("icacls.exe")
        .arg(path)
        .args([
            "/inheritance:r",
            "/grant:r",
            "*S-1-5-18:(F)",
            "/grant:r",
            "*S-1-3-4:(F)",
        ])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()?;
    if !status.success() {
        return Err(Error::Safety(format!(
            "could not apply a restrictive ACL to {}",
            path.display()
        )));
    }
    Ok(())
}
pub fn secure_dir(path: &Path) -> Result<()> {
    <NativePlatform as super::PlatformPermissions>::secure_dir(path)
}
pub fn secure_file(path: &Path) -> Result<()> {
    <NativePlatform as super::PlatformPermissions>::secure_file(path)
}
pub fn process_identity(pid: u32) -> Option<u64> {
    use windows_sys::Win32::{
        Foundation::{CloseHandle, FILETIME},
        System::Threading::{GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION},
    };
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if h.is_null() {
            return None;
        }
        let (mut c, mut e, mut k, mut u) = (
            FILETIME::default(),
            FILETIME::default(),
            FILETIME::default(),
            FILETIME::default(),
        );
        let ok = GetProcessTimes(h, &mut c, &mut e, &mut k, &mut u);
        CloseHandle(h);
        (ok != 0).then_some(((c.dwHighDateTime as u64) << 32) | c.dwLowDateTime as u64)
    }
}
pub fn stop_process(pid: u32, identity: Option<u64>, session_id: &str, force: bool) -> Result<()> {
    <NativePlatform as super::ProcessController>::stop(pid, identity, session_id, force)
}

pub struct SessionProcessGuard(windows_sys::Win32::Foundation::HANDLE);
impl Drop for SessionProcessGuard {
    fn drop(&mut self) {
        unsafe {
            windows_sys::Win32::Foundation::CloseHandle(self.0);
        }
    }
}

pub fn configure_session_process(
    child: &std::process::Child,
    id: &str,
) -> Result<SessionProcessGuard> {
    use std::{os::windows::io::AsRawHandle, ptr, thread};
    use windows_sys::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
        JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectExtendedLimitInformation,
        SetInformationJobObject,
    };
    unsafe {
        let job = CreateJobObjectW(ptr::null(), ptr::null());
        if job.is_null() {
            return Err(std::io::Error::last_os_error().into());
        }
        let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
        info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        if SetInformationJobObject(
            job,
            JobObjectExtendedLimitInformation,
            &info as *const _ as _,
            std::mem::size_of_val(&info) as u32,
        ) == 0
            || AssignProcessToJobObject(job, child.as_raw_handle() as _) == 0
        {
            windows_sys::Win32::Foundation::CloseHandle(job);
            return Err(std::io::Error::last_os_error().into());
        }
        let current = windows_sys::Win32::System::Threading::GetCurrentProcess();
        let mut control_job = std::ptr::null_mut();
        if windows_sys::Win32::Foundation::DuplicateHandle(
            current,
            job,
            current,
            &mut control_job,
            0,
            0,
            windows_sys::Win32::Foundation::DUPLICATE_SAME_ACCESS,
        ) == 0
        {
            windows_sys::Win32::Foundation::CloseHandle(job);
            return Err(std::io::Error::last_os_error().into());
        }
        let pipe_id = id.to_owned();
        let pid = child.id();
        let job_value = control_job as usize;
        thread::spawn(move || control_server(job_value as _, pid, &pipe_id));
        Ok(SessionProcessGuard(job))
    }
}

fn pipe_name(id: &str) -> Vec<u16> {
    use std::os::windows::ffi::OsStrExt;
    std::ffi::OsStr::new(&format!(r"\\.\pipe\agentwt-{id}"))
        .encode_wide()
        .chain(Some(0))
        .collect()
}
fn send_control(session_id: &str, command: u8) -> Result<()> {
    use std::ptr;
    use windows_sys::Win32::{
        Foundation::{CloseHandle, GENERIC_WRITE, INVALID_HANDLE_VALUE},
        Storage::FileSystem::{CreateFileW, OPEN_EXISTING, WriteFile},
    };
    let name = pipe_name(session_id);
    unsafe {
        let pipe = CreateFileW(
            name.as_ptr(),
            GENERIC_WRITE,
            0,
            ptr::null(),
            OPEN_EXISTING,
            0,
            ptr::null_mut(),
        );
        if pipe == INVALID_HANDLE_VALUE {
            return Err(Error::Safety(
                "session control pipe is unavailable; the runner may have exited".into(),
            ));
        }
        let mut written = 0;
        let ok = WriteFile(
            pipe,
            &command as *const _ as _,
            1,
            &mut written,
            ptr::null_mut(),
        );
        CloseHandle(pipe);
        if ok == 0 || written != 1 {
            return Err(std::io::Error::last_os_error().into());
        }
    }
    Ok(())
}
fn control_server(job: windows_sys::Win32::Foundation::HANDLE, pid: u32, id: &str) {
    use std::ptr;
    use windows_sys::Win32::{
        Foundation::{CloseHandle, INVALID_HANDLE_VALUE},
        Storage::FileSystem::{PIPE_ACCESS_INBOUND, ReadFile},
        System::{
            Console::{CTRL_BREAK_EVENT, GenerateConsoleCtrlEvent},
            JobObjects::TerminateJobObject,
            Pipes::{
                ConnectNamedPipe, CreateNamedPipeW, PIPE_READMODE_BYTE, PIPE_REJECT_REMOTE_CLIENTS,
                PIPE_TYPE_BYTE, PIPE_WAIT,
            },
        },
    };
    let name = pipe_name(id);
    unsafe {
        let pipe = CreateNamedPipeW(
            name.as_ptr(),
            PIPE_ACCESS_INBOUND,
            PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
            1,
            1,
            1,
            0,
            ptr::null(),
        );
        if pipe == INVALID_HANDLE_VALUE {
            CloseHandle(job);
            return;
        }
        let _ = ConnectNamedPipe(pipe, ptr::null_mut());
        let mut command = 0u8;
        let mut read = 0;
        if ReadFile(
            pipe,
            &mut command as *mut _ as _,
            1,
            &mut read,
            ptr::null_mut(),
        ) != 0
            && read == 1
        {
            if command == b'F' {
                let _ = TerminateJobObject(job, 1);
            } else {
                let _ = GenerateConsoleCtrlEvent(CTRL_BREAK_EVENT, pid);
            }
        }
        CloseHandle(pipe);
        CloseHandle(job);
    }
}

pub fn atomic_replace(source: &Path, destination: &Path) -> Result<()> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::{
        MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH, MoveFileExW,
    };
    let from = source
        .as_os_str()
        .encode_wide()
        .chain(Some(0))
        .collect::<Vec<_>>();
    let to = destination
        .as_os_str()
        .encode_wide()
        .chain(Some(0))
        .collect::<Vec<_>>();
    unsafe {
        if MoveFileExW(
            from.as_ptr(),
            to.as_ptr(),
            MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
        ) == 0
        {
            return Err(std::io::Error::last_os_error().into());
        }
    }
    Ok(())
}

pub fn canonicalize(path: &Path) -> Result<std::path::PathBuf> {
    use std::os::windows::ffi::{OsStrExt, OsStringExt};
    let canonical = path.canonicalize()?;
    let wide = canonical.as_os_str().encode_wide().collect::<Vec<_>>();
    let verbatim = [b'\\' as u16, b'\\' as u16, b'?' as u16, b'\\' as u16];
    let unc = [b'U' as u16, b'N' as u16, b'C' as u16, b'\\' as u16];
    let native = if wide.starts_with(&verbatim) && wide[4..].starts_with(&unc) {
        let mut result = vec![b'\\' as u16, b'\\' as u16];
        result.extend_from_slice(&wide[8..]);
        result
    } else if wide.starts_with(&verbatim) {
        wide[4..].to_vec()
    } else {
        wide
    };
    Ok(std::path::PathBuf::from(std::ffi::OsString::from_wide(
        &native,
    )))
}
