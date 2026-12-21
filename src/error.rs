use std::{io, path::PathBuf, process::ExitStatus};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(
        "not inside a Git repository; run `git init` to create one, or cd into an existing repository"
    )]
    NotRepository,
    #[error("invalid session name `{0}`: {1}")]
    InvalidName(String, String),
    #[error("safety check failed: {0}")]
    Safety(String),
    #[error("configuration error: {0}")]
    Config(String),
    #[error("session `{0}` was not found")]
    SessionNotFound(String),
    #[error("session `{0}` already exists")]
    SessionExists(String),
    #[error("required executable `{0}` was not found on PATH")]
    MissingExecutable(String),
    #[error("Git command failed ({status}): {stderr}")]
    Git { status: ExitStatus, stderr: String },
    #[error("state file is invalid at {path}: {source}")]
    State {
        path: PathBuf,
        source: serde_json::Error,
    },
    #[error("state file at {path} has unsupported version {version}")]
    StateVersion { path: PathBuf, version: u32 },
    #[error("timed out waiting for the {0} lock")]
    LockTimeout(String),
    #[error("agent exited with status {0}")]
    AgentExit(i32),
    #[error("{0}")]
    Message(String),
    #[error(transparent)]
    Io(#[from] io::Error),
    #[error(transparent)]
    Toml(#[from] toml::de::Error),
    #[error(transparent)]
    Json(#[from] serde_json::Error),
}

impl Error {
    pub fn exit_code(&self) -> i32 {
        match self {
            Self::InvalidName(_, _) | Self::Config(_) => 2,
            Self::Safety(_) | Self::SessionExists(_) | Self::LockTimeout(_) => 3,
            Self::MissingExecutable(_) => 4,
            Self::AgentExit(code) => *code,
            _ => 1,
        }
    }

    /// Append the next step to an error without repeating its own prefix.
    ///
    /// Wrapping `Safety` in `Safety` renders as "safety check failed: safety
    /// check failed: ...", which buries the actual cause.
    pub fn with_hint(self, hint: &str) -> Self {
        match self {
            Self::Safety(message) => Self::Safety(format!("{message} ({hint})")),
            other => Self::Message(format!("{other} ({hint})")),
        }
    }
}

pub type Result<T> = std::result::Result<T, Error>;
