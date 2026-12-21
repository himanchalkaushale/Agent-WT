use std::{
    ffi::{OsStr, OsString},
    path::{Component, Path, PathBuf},
    process::{Child, Command, Stdio},
};

use crate::{
    Error, Result,
    config::{AgentSpec, Config},
    terminal::find_executable,
};

pub trait AgentAdapter {
    fn spawn(&self, cwd: &Path, forwarded: &[String]) -> Result<Child>;
    fn executable(&self) -> &OsStr;
}

pub struct ConfiguredAgent {
    spec: AgentSpec,
    executable: PathBuf,
}
impl ConfiguredAgent {
    pub fn new(config: &Config, name: &str) -> Result<Self> {
        let spec = config.agent(name)?;
        let executable = resolve_agent_executable(&spec)
            .ok_or_else(|| Error::MissingExecutable(spec.executable.clone()))?;
        Ok(Self { spec, executable })
    }
}
impl AgentAdapter for ConfiguredAgent {
    fn executable(&self) -> &OsStr {
        self.executable.as_os_str()
    }
    fn spawn(&self, cwd: &Path, forwarded: &[String]) -> Result<Child> {
        validate_windows_shim_args(&self.executable.to_string_lossy(), &self.spec.args)?;
        validate_windows_shim_args(&self.executable.to_string_lossy(), forwarded)?;
        let run_dir = match &self.spec.workdir {
            Some(workdir) => {
                let relative = Path::new(workdir);
                if relative.is_absolute()
                    || relative.components().any(|component| {
                        matches!(
                            component,
                            Component::ParentDir | Component::RootDir | Component::Prefix(_)
                        )
                    })
                {
                    return Err(Error::Config(format!(
                        "agent workdir must be a relative path inside the worktree: {workdir}"
                    )));
                }
                let dir = cwd.join(relative);
                if !dir.is_dir() {
                    return Err(Error::Config(format!(
                        "agent workdir does not exist: {}",
                        dir.display()
                    )));
                }
                dir
            }
            None => cwd.to_owned(),
        };
        let mut command = Command::new(&self.executable);
        command
            .current_dir(&run_dir)
            .args(self.spec.args.iter().map(|arg| expand(arg, cwd)))
            .args(forwarded)
            .envs(
                self.spec
                    .env
                    .iter()
                    .map(|(key, value)| (key.as_str(), expand(value, cwd))),
            )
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

/// Finds the executable for an adapter, trying the configured command first and
/// then any `detect` candidates.
pub fn resolve_agent_executable(spec: &AgentSpec) -> Option<PathBuf> {
    find_executable(&spec.executable).or_else(|| {
        spec.detect
            .iter()
            .find_map(|candidate| find_executable(candidate))
    })
}

fn expand(value: &str, worktree: &Path) -> OsString {
    let worktree = worktree.to_string_lossy();
    OsString::from(
        value
            .replace("{worktree}", &worktree)
            .replace("{cwd}", &worktree),
    )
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
