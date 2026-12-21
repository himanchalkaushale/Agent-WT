use std::{
    ffi::{OsStr, OsString},
    path::{Path, PathBuf},
    process::{Command, Output},
};

use bstr::ByteSlice;

use crate::{Error, Result};

pub trait CommandRunner: Send + Sync {
    fn output(&self, program: &OsStr, args: &[OsString], cwd: Option<&Path>) -> Result<Output>;
}

pub struct NativeRunner;
impl CommandRunner for NativeRunner {
    fn output(&self, program: &OsStr, args: &[OsString], cwd: Option<&Path>) -> Result<Output> {
        let mut command = Command::new(program);
        command.args(args);
        if let Some(cwd) = cwd {
            command.current_dir(cwd);
        }
        Ok(command.output()?)
    }
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct WorktreeRecord {
    pub path: PathBuf,
    pub head: Option<String>,
    pub branch: Option<String>,
    pub bare: bool,
    pub detached: bool,
    pub locked: bool,
    pub prunable: bool,
}

pub trait GitBackend {
    fn run(&self, cwd: &Path, args: &[OsString]) -> Result<Vec<u8>>;
    fn worktrees(&self, cwd: &Path) -> Result<Vec<WorktreeRecord>>;
}

pub struct Git {
    executable: OsString,
    runner: Box<dyn CommandRunner>,
}
impl Git {
    pub fn new(executable: Option<PathBuf>) -> Self {
        Self {
            executable: executable
                .unwrap_or_else(|| PathBuf::from(if cfg!(windows) { "git.exe" } else { "git" }))
                .into_os_string(),
            runner: Box::new(NativeRunner),
        }
    }
    pub fn command(&self, cwd: &Path, args: &[&str]) -> Result<Vec<u8>> {
        self.run(cwd, &args.iter().map(OsString::from).collect::<Vec<_>>())
    }
    pub fn executable(&self) -> &OsStr {
        &self.executable
    }
    pub fn text(&self, cwd: &Path, args: &[&str]) -> Result<String> {
        Ok(String::from_utf8_lossy(&self.command(cwd, args)?)
            .trim()
            .to_owned())
    }
    pub fn success(&self, cwd: &Path, args: &[OsString]) -> Result<bool> {
        let output = self.runner.output(&self.executable, args, Some(cwd))?;
        Ok(output.status.success())
    }
    /// Runs Git and returns the raw output without treating a non-zero exit
    /// status as an error. Use this for commands such as
    /// `merge-tree --write-tree` where exit code 1 carries information.
    pub fn raw_output(&self, cwd: &Path, args: &[&str]) -> Result<Output> {
        let args: Vec<OsString> = args.iter().map(OsString::from).collect();
        self.runner
            .output(&self.executable, &args, Some(cwd))
            .map_err(|e| match e {
                Error::Io(io) if io.kind() == std::io::ErrorKind::NotFound => {
                    Error::MissingExecutable(self.executable.to_string_lossy().into())
                }
                other => other,
            })
    }
}
impl GitBackend for Git {
    fn run(&self, cwd: &Path, args: &[OsString]) -> Result<Vec<u8>> {
        let output = self
            .runner
            .output(&self.executable, args, Some(cwd))
            .map_err(|e| match e {
                Error::Io(io) if io.kind() == std::io::ErrorKind::NotFound => {
                    Error::MissingExecutable(self.executable.to_string_lossy().into())
                }
                other => other,
            })?;
        if !output.status.success() {
            return Err(Error::Git {
                status: output.status,
                stderr: String::from_utf8_lossy(&output.stderr).trim().into(),
            });
        }
        Ok(output.stdout)
    }
    fn worktrees(&self, cwd: &Path) -> Result<Vec<WorktreeRecord>> {
        parse_porcelain(&self.run(
            cwd,
            &[
                "worktree".into(),
                "list".into(),
                "--porcelain".into(),
                "-z".into(),
            ],
        )?)
    }
}

pub fn parse_porcelain(bytes: &[u8]) -> Result<Vec<WorktreeRecord>> {
    let mut result = Vec::new();
    let mut current: Option<WorktreeRecord> = None;
    for field in bytes.split(|b| *b == 0) {
        if field.is_empty() {
            if let Some(w) = current.take() {
                result.push(w);
            }
            continue;
        }
        if let Some(path) = field.strip_prefix(b"worktree ") {
            if let Some(w) = current.take() {
                result.push(w);
            }
            current = Some(WorktreeRecord {
                path: bytes_to_path(path),
                head: None,
                branch: None,
                bare: false,
                detached: false,
                locked: false,
                prunable: false,
            });
        } else if let Some(w) = current.as_mut() {
            if let Some(v) = field.strip_prefix(b"HEAD ") {
                w.head = Some(v.to_str_lossy().into());
            } else if let Some(v) = field.strip_prefix(b"branch ") {
                w.branch = Some(
                    v.strip_prefix(b"refs/heads/")
                        .unwrap_or(v)
                        .to_str_lossy()
                        .into(),
                );
            } else if field == b"bare" {
                w.bare = true;
            } else if field == b"detached" {
                w.detached = true;
            } else if field.starts_with(b"locked") {
                w.locked = true;
            } else if field.starts_with(b"prunable") {
                w.prunable = true;
            }
        }
    }
    if let Some(w) = current {
        result.push(w);
    }
    Ok(result)
}

#[cfg(unix)]
fn bytes_to_path(bytes: &[u8]) -> PathBuf {
    use std::os::unix::ffi::OsStrExt;
    PathBuf::from(OsStr::from_bytes(bytes))
}
#[cfg(windows)]
fn bytes_to_path(bytes: &[u8]) -> PathBuf {
    PathBuf::from(String::from_utf8_lossy(bytes).into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parses_nul_porcelain() {
        let w = parse_porcelain(b"worktree /tmp/a\0HEAD abc\0branch refs/heads/main\0\0worktree /tmp/b\0HEAD def\0detached\0\0").unwrap();
        assert_eq!(w.len(), 2);
        assert_eq!(w[0].branch.as_deref(), Some("main"));
        assert!(w[1].detached);
    }

    #[test]
    fn porcelain_parser_never_panics_on_arbitrary_bytes() {
        let mut state = 0xdead_beef_cafe_babeu64;
        for _ in 0..2_000 {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            let len = (state % 64) as usize;
            let mut bytes = Vec::with_capacity(len);
            for _ in 0..len {
                state ^= state << 13;
                state ^= state >> 7;
                state ^= state << 17;
                bytes.push((state & 0xff) as u8);
            }
            let _ = parse_porcelain(&bytes);
        }
    }
}
