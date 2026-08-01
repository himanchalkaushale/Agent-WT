use std::{
    ffi::{OsStr, OsString},
    path::Path,
    process::{Child, Command, Stdio},
};

use crate::{Error, Result, config::Config, terminal::find_executable};

pub trait AgentAdapter {
    fn spawn(&self, cwd: &Path, forwarded: &[String]) -> Result<Child>;
    fn executable(&self) -> &OsStr;
}

pub struct ConfiguredAgent {
    executable: std::path::PathBuf,
    args: Vec<String>,
}
impl ConfiguredAgent {
    pub fn new(config: &Config, name: &str) -> Result<Self> {
        let (configured, args) = config.agent(name)?;
        let executable = find_executable(&configured)
            .ok_or_else(|| Error::MissingExecutable(configured.clone()))?;
        Ok(Self { executable, args })
    }
}
impl AgentAdapter for ConfiguredAgent {
    fn executable(&self) -> &OsStr {
        self.executable.as_os_str()
    }
    fn spawn(&self, cwd: &Path, forwarded: &[String]) -> Result<Child> {
        validate_windows_shim_args(&self.executable.to_string_lossy(), forwarded)?;
        let mut command = Command::new(&self.executable);
        command
            .current_dir(cwd)
            .args(self.args.iter().map(OsString::from))
            .args(forwarded)
            .stdin(Stdio::inherit())
            .stdout(Stdio::inherit())
            .stderr(Stdio::inherit());
        #[cfg(unix)]
        {
            use std::os::unix::process::CommandExt;
            command.process_group(0);
        }
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            command.creation_flags(0x0000_0200);
        }
        Ok(command.spawn()?)
    }
}
fn validate_windows_shim_args(executable: &str, args: &[String]) -> Result<()> {
    if cfg!(windows)
        && ["cmd", "bat"].contains(
            &std::path::Path::new(executable)
                .extension()
                .and_then(|x| x.to_str())
                .unwrap_or_default()
                .to_ascii_lowercase()
                .as_str(),
        )
        && args
            .iter()
            .any(|a| a.chars().any(|c| matches!(c, '\r' | '\n' | '\0')))
    {
        return Err(Error::Safety(
            "unsafe control character in argument forwarded to a Windows command shim".into(),
        ));
    }
    Ok(())
}
