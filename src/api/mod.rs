//! Typed, serializable data returned by the core service.
//!
//! The CLI, TUI, and local web UI all consume these types. Nothing in this
//! module prints to stdout or mutates state.

use serde::{Deserialize, Serialize};

/// Repository-level information shared by every frontend.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RepoInfo {
    pub name: String,
    pub root: String,
    pub common_dir: String,
    pub base_branch: Option<String>,
    pub remote: Option<String>,
}

/// One managed session or one external Git worktree.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorktreeInfo {
    pub id: String,
    pub name: String,
    pub managed: bool,
    pub platform: String,
    pub branch: Option<String>,
    pub base: Option<String>,
    pub path: String,
    /// Whether the worktree directory still exists on disk. A managed session
    /// whose directory is gone is a stale record that `forget` can drop.
    pub present: bool,
    pub clean: Option<bool>,
    pub agent_status: String,
    pub agent: Option<String>,
    pub head: Option<String>,
    pub ahead: Option<u32>,
    pub behind: Option<u32>,
    pub created_at: Option<u64>,
    pub last_sync_at: Option<u64>,
    pub last_commit_at: Option<u64>,
    pub last_result: Option<String>,
    pub pr: Option<PrStatus>,
    pub pr_reason: Option<String>,
}

/// Pull/merge request state for a worktree branch.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PrStatus {
    pub provider: String,
    pub number: u64,
    pub title: String,
    pub state: String,
    pub url: String,
    pub checks: Option<String>,
    pub review: Option<String>,
    pub mergeable: Option<String>,
    pub base_ref: Option<String>,
    pub head_ref: Option<String>,
    pub updated_at: Option<u64>,
}

/// Result of looking up a PR/MR. `status` is `None` when the lookup could not
/// be performed; `reason` explains why.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PrLookup {
    pub status: Option<PrStatus>,
    pub reason: Option<String>,
}

/// One configured agent adapter and whether it is installed.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentInfo {
    pub name: String,
    pub executable: String,
    pub resolved: Option<String>,
    pub available: bool,
    pub priority: u32,
    pub aliases: Vec<String>,
    pub workdir: Option<String>,
    pub env_keys: Vec<String>,
}

/// Structured result of `agentwt doctor`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DoctorReport {
    pub repository: String,
    pub terminal: Option<String>,
    pub agents_found: Vec<AgentInfo>,
    pub agents_missing: Vec<String>,
    pub selected_agent: Option<String>,
    pub warnings: Vec<String>,
    pub issues: Vec<String>,
}

/// Everything a dashboard needs in one read-only call.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Snapshot {
    pub repo: RepoInfo,
    pub worktrees: Vec<WorktreeInfo>,
    pub agents: Vec<AgentInfo>,
    pub doctor: DoctorReport,
    pub generated_at: u64,
}

/// Result of previewing a merge without touching any working tree.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MergePreview {
    /// True when Git can merge the branch without conflicts.
    pub clean: bool,
    /// Conflicting paths, empty when `clean` is true.
    pub conflicts: Vec<String>,
    /// Branch that would receive the merge.
    pub target: String,
    /// Branch that would be merged in.
    pub branch: String,
    /// Tree object written by `git merge-tree`, when the merge is clean.
    pub tree: Option<String>,
    /// Worktree that has `target` checked out.
    pub target_path: String,
}

/// Working-tree changes for one session, relative to its base branch.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiffResult {
    /// `git diff --stat` output.
    pub stat: String,
    /// Unified diff patch.
    pub patch: String,
    /// Reference the diff is computed against.
    pub base: String,
    /// Names of changed files.
    pub files: Vec<DiffFile>,
}

/// One changed file in a session diff.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiffFile {
    pub path: String,
    pub added: u32,
    pub removed: u32,
    /// True when the file is not tracked by Git yet.
    pub untracked: bool,
}

/// Recent supervisor log lines for one session.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LogsView {
    pub lines: Vec<String>,
    pub path: Option<String>,
    pub truncated: bool,
}

/// Result of one session in a batch create request.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BatchStartItem {
    pub name: String,
    pub ok: bool,
    pub stdout: String,
    pub stderr: String,
}

/// Results of a batch create request.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BatchStartResult {
    pub results: Vec<BatchStartItem>,
}
