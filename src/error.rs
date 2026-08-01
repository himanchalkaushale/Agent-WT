use std::{io, path::PathBuf, process::ExitStatus};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("not inside a Git repository")]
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
            Self::Safety(_) | Self::SessionExists(_) => 3,
            Self::MissingExecutable(_) => 4,
            _ => 1,
        }
    }
}

pub type Result<T> = std::result::Result<T, Error>;
