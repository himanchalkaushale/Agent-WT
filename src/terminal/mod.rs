use std::{
    env,
    ffi::OsString,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

use crate::{Error, Result, config::Config};

pub trait TerminalLauncher {
    fn launch(
        &self,
        worktree: &Path,
        title: &str,
        run_agent: Option<&str>,
        args: &[String],
    ) -> Result<()>;
    fn executable(&self) -> Option<&str>;
}

pub struct NativeTerminal {
    kind: String,
    executable: Option<String>,
    template: Vec<String>,
}
impl NativeTerminal {
    pub fn from_config(config: &Config, override_kind: Option<&str>) -> Result<Self> {
        let kind = override_kind.unwrap_or(&config.terminal.kind);
        let resolved = if kind == "auto" {
            if cfg!(windows) {
                "windows-terminal"
            } else {
                "konsole"
            }
        } else {
            kind
        };
        Ok(match resolved {
            "none" => Self {
                kind: resolved.into(),
                executable: None,
                template: vec![],
            },
            "konsole" => Self {
                kind: resolved.into(),
                executable: Some("konsole".into()),
                template: vec![],
            },
            "windows-terminal" => Self {
                kind: resolved.into(),
                executable: Some("wt.exe".into()),
                template: vec![],
            },
            "custom" => {
                let c = config
                    .terminal
                    .custom
                    .as_ref()
                    .ok_or_else(|| Error::Config("missing custom terminal".into()))?;
                Self {
                    kind: resolved.into(),
                    executable: Some(c.executable.clone()),
                    template: c.args.clone(),
                }
            }
            other => return Err(Error::Config(format!("unknown terminal adapter `{other}`"))),
        })
    }
    pub fn available(&self) -> bool {
        self.executable.as_deref().is_none_or(executable_exists)
    }
}
impl TerminalLauncher for NativeTerminal {
    fn executable(&self) -> Option<&str> {
        self.executable.as_deref()
    }
    fn launch(
        &self,
        worktree: &Path,
        title: &str,
        run_agent: Option<&str>,
        args: &[String],
    ) -> Result<()> {
        let Some(exe) = &self.executable else {
            return Ok(());
        };
        if !executable_exists(exe) {
            return Err(Error::MissingExecutable(exe.clone()));
        }
        let current = env::current_exe()?;
        let mut command = Command::new(exe);
        match self.kind.as_str() {
            "konsole" => {
                command.args([
                    OsString::from("--separate"),
                    OsString::from("--workdir"),
                    worktree.as_os_str().into(),
                    OsString::from("-p"),
                    OsString::from(format!("tabtitle={title}")),
                ]);
                if let Some(id) = run_agent {
                    command
                        .arg("-e")
                        .arg(&current)
                        .arg("_run")
                        .arg(id)
                        .arg("--")
                        .args(args);
                }
            }
            "windows-terminal" => {
                command
                    .args(["-w", "new", "new-tab", "-d"])
                    .arg(worktree)
                    .arg("--title")
                    .arg(title)
                    .arg("--suppressApplicationTitle");
                if let Some(id) = run_agent {
                    command
                        .arg(&current)
                        .arg("_run")
                        .arg(id)
                        .arg("--")
                        .args(args);
                }
            }
            "custom" => {
                for item in &self.template {
                    command.arg(expand(item, worktree, title, run_agent.unwrap_or("")));
                }
            }
            _ => unreachable!(),
        }
        command
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            command.creation_flags(0x0000_0200 | 0x0800_0000);
        }
        command.spawn()?;
        Ok(())
    }
}
fn expand(value: &str, worktree: &Path, title: &str, id: &str) -> OsString {
    OsString::from(
        value
            .replace("{worktree}", &worktree.to_string_lossy())
            .replace("{name}", title)
            .replace("{session_id}", id),
    )
}
pub fn executable_exists(exe: &str) -> bool {
    find_executable(exe).is_some()
}
pub fn find_executable(exe: &str) -> Option<PathBuf> {
    let p = Path::new(exe);
    if p.components().count() > 1 {
        return p.is_file().then(|| p.to_owned());
    }
    env::var_os("PATH").and_then(|paths| {
        env::split_paths(&paths)
            .flat_map(|dir| candidates(dir, exe))
            .find(|path| path.is_file())
    })
}
fn candidates(dir: PathBuf, exe: &str) -> Vec<PathBuf> {
    if cfg!(windows) && Path::new(exe).extension().is_none() {
        vec![
            dir.join(format!("{exe}.exe")),
            dir.join(format!("{exe}.cmd")),
            dir.join(format!("{exe}.bat")),
        ]
    } else {
        vec![dir.join(exe)]
    }
}
