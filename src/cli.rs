use std::path::PathBuf;
use std::time::Duration;

use clap::{Args, CommandFactory, Parser, Subcommand};

use crate::{Result, worktree::Service};

#[derive(Debug, Parser)]
#[command(
    name = "agentwt",
    version,
    about = "Safe, cross-platform Git worktrees for coding agents",
    long_about = "Give every coding task its own branch, worktree, terminal, and supervised agent \
process without disturbing your main checkout.\n\n\
agentwt never commits, stashes, resets, or force-pushes on your behalf.
\
Merging is explicit and local only, and pushing is always a separate command.",
    subcommand_help_heading = "COMMANDS",
    arg_required_else_help = true,
    after_help = "QUICK START\n  \
agentwt start auth-refactor\n  \
agentwt list --status\n  \
agentwt open auth-refactor --agent\n  \
agentwt sync auth-refactor\n  \
agentwt cleanup auth-refactor --yes\n\n\
Run `agentwt --help` for the full command map.",
    after_long_help = "COMMAND MAP\n  \
Set up\n    \
init         Write .agentwt.toml (alias: configure)\n    \
doctor       Check Git, terminal, agents, and state (alias: check)\n    \
agents       List configured agent adapters (alias: agent)\n\n  \
Create and enter\n    \
start        Create a branch + worktree and launch an agent (aliases: new, create)\n    \
open         Reopen a session in its terminal (alias: o)\n    \
list         Show managed sessions (alias: ls)\n\n  \
Work and synchronize\n    \
sync         Rebase a session onto its base (alias: pull)\n    \
stop         Stop the running agent (alias: kill)\n    \
logs         Print recent supervisor log lines\n    \
diff         Show the changes in a session worktree\n\n  \
Integrate\n    \
merge        Merge a session branch locally (alias: integrate)\n    \
push         Push a branch to its remote\n\n  \
Dashboard\n    \
snapshot     Emit one JSON snapshot for dashboards (alias: snap)\n    \
ui           Open the terminal dashboard (alias: tui)\n    \
serve        Serve the local web UI and JSON API (alias: web)\n\n  \
Finish and repair\n    \
cleanup      Remove a worktree and branch (aliases: rm, remove)\n    \
forget       Drop a stale record only (alias: drop)\n    \
reconcile    Compare state with Git and the filesystem (alias: repair)\n    \
gc           Drop stale records and prune Git metadata (alias: prune)\n    \
plan         Preview start/sync/cleanup as JSON (alias: preview)\n\n  \
Shell\n    \
completions  Print a shell completion script (alias: completion)\n\n\
QUICK START\n  \
agentwt start auth-refactor          Create a worktree and launch an agent\n  \
agentwt list --status                See every session and whether it is clean\n  \
agentwt open auth-refactor --agent   Reopen the agent\n  \
agentwt sync auth-refactor           Rebase onto the recorded base\n  \
agentwt ui                           Open the terminal dashboard\n  \
agentwt serve --open                 Open the local web dashboard\n  \
agentwt cleanup auth-refactor --yes  Remove a merged session\n\n\
SAFETY\n  \
agentwt never commits, stashes, resets, or force-pushes.\n  \
merge is local only, refuses a dirty target or a running agent, and never resolves conflicts.\n  \
push is always a separate command.\n  \
Use --dry-run or `agentwt plan` to preview; use --yes to confirm mutations."
)]
pub struct Cli {
    /// Path to the Git executable to use instead of the one on PATH
    #[arg(long, global = true, value_name = "GIT", display_order = 900)]
    pub git: Option<PathBuf>,
    /// Seconds to wait for a repository or session lock
    #[arg(
        long,
        global = true,
        value_name = "SECONDS",
        default_value_t = 30,
        display_order = 901
    )]
    pub lock_timeout: u64,
    #[command(subcommand)]
    pub command: Command,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    /// Inspect the repository and write a configuration file
    #[command(
        visible_alias = "configure",
        display_order = 10,
        long_about = "Discover the current Git repository, report the terminal and agent \
integrations, and write a configuration file.\n\n\
The repository configuration is written to <main-worktree>/.agentwt.toml. With --global, the user \
configuration is written to the platform config directory instead. An existing file is never \
overwritten.",
        after_help = "EXAMPLES:\n  \
agentwt init\n  \
agentwt init --dry-run\n  \
agentwt init --global",
        after_long_help = "EXAMPLES:\n  \
agentwt init\n  \
agentwt init --dry-run\n  \
agentwt init --global\n\n\
NOTES:\n  \
- init must run inside a Git repository, even with --global.\n  \
- --dry-run prints the target path without writing.\n  \
- init writes immediately; it only creates a file that does not exist, so it does not ask for confirmation.\n  \
- An existing configuration file is reported and left untouched.\n\n\
SEE ALSO:\n  \
agentwt doctor, agentwt start"
    )]
    Init(InitArgs),
    /// Create a worktree for a task and launch an agent in it
    #[command(
        visible_aliases = ["new", "create"],
        display_order = 20,
        long_about = "Create an isolated branch and linked worktree for one task, copy selected \
local configuration, record the session, and launch the configured agent in a terminal.\n\n\
Defaults:\n  \
branch   agent/<name>\n  \
worktree <parent>/.<repo>.agentwt/<name>\n  \
base     the current branch's committed HEAD\n  \
agent    auto-detect by priority (see `agentwt agents`)\n  \
terminal auto-detect Windows Terminal or Konsole\n\n\
The source worktree must be clean unless --allow-dirty is supplied. Ignored files are excluded \
from the clean check. The branch and directory are never reused automatically.",
        after_help = "EXAMPLES:\n  \
agentwt start auth-refactor\n  \
agentwt start payment-tests --agent codex\n  \
agentwt start spike --base release/2026-q3 --no-launch\n  \
agentwt start review -- --model opus",
        after_long_help = "EXAMPLES:\n  \
agentwt start auth-refactor\n  \
agentwt start payment-tests --agent codex\n  \
agentwt start spike --base release/2026-q3 --no-launch\n  \
agentwt start review -- --model opus\n\n\
NOTES:\n  \
- Arguments after `--` are forwarded to the agent and stored with the session.\n  \
- --no-launch creates the worktree without opening a terminal.\n  \
- --allow-dirty authorizes creation from a dirty source; unrelated changes are not copied.\n  \
- A repository with no commits gets an initial commit automatically so the session has a base to branch from.\n  \
- Only .env*, .claude/, and .cursor/ local files are migrated.\n  \
- Creation and migration failures roll back the worktree and branch.\n  \
- Terminal-launch failure keeps the worktree; use `agentwt open <name>`.\n\n\
SEE ALSO:\n  \
agentwt open, agentwt list, agentwt plan start"
    )]
    Start(StartArgs),
    /// List managed sessions
    #[command(
        visible_alias = "ls",
        display_order = 30,
        long_about = "List managed sessions, optionally including external Git worktrees and a \
clean/dirty check.\n\n\
The STATUS column shows created, running, stale-runner, synced, exited:<code>, or external. With \
--status, a CLEAN column is added. --json emits stable structured output including the session id.",
        after_help = "EXAMPLES:\n  \
agentwt list\n  \
agentwt list --status\n  \
agentwt list --all --status\n  \
agentwt list --json",
        after_long_help = "EXAMPLES:\n  \
agentwt list\n  \
agentwt list --status\n  \
agentwt list --all --status\n  \
agentwt list --json\n\n\
NOTES:\n  \
- --all includes registered worktrees that agentwt does not manage; they are never adopted.\n  \
- --status runs `git status` in each worktree and is slower.\n  \
- --json is suitable for scripts; the id field can be passed to the hidden `_run` supervisor.\n\n\
SEE ALSO:\n  \
agentwt start, agentwt open, agentwt doctor"
    )]
    List(ListArgs),
    /// Reopen an existing session in a terminal
    #[command(
        visible_alias = "o",
        display_order = 40,
        long_about = "Open an existing session's worktree in its recorded terminal. Without \
--agent, the terminal's default shell is opened. With --agent, the recorded agent adapter is \
launched through the supervised `_run` process.\n\n\
Arguments passed to `start` after `--` are stored with the session and reused unless new \
arguments are supplied.",
        after_help = "EXAMPLES:\n  \
agentwt open auth-refactor\n  \
agentwt open auth-refactor --agent\n  \
agentwt open auth-refactor --agent -- --model sonnet",
        after_long_help = "EXAMPLES:\n  \
agentwt open auth-refactor\n  \
agentwt open auth-refactor --agent\n  \
agentwt open auth-refactor --agent -- --model sonnet\n\n\
NOTES:\n  \
- The session's recorded terminal is used, not the current configuration default.\n  \
- The recorded worktree must still exist; use `agentwt reconcile` if it is missing.\n  \
- Only one supervised agent can run per session.\n\n\
SEE ALSO:\n  \
agentwt start, agentwt stop, agentwt list"
    )]
    Open(OpenArgs),
    /// Rebase a session onto its recorded base branch
    #[command(
        visible_alias = "pull",
        display_order = 50,
        long_about = "Fetch the recorded remote and rebase the session branch onto \
<remote>/<base>.\n\n\
Sync refuses sessions that are running, dirty, detached, or in the middle of another Git \
operation. It never stashes, merges, resets, pushes, or force-pushes. Progress is persisted after \
each session, so a later conflict does not discard earlier work.",
        after_help = "EXAMPLES:\n  \
agentwt sync auth-refactor --dry-run\n  \
agentwt sync auth-refactor\n  \
agentwt sync --all",
        after_long_help = "EXAMPLES:\n  \
agentwt sync auth-refactor --dry-run\n  \
agentwt sync auth-refactor\n  \
agentwt sync --all\n\n\
NOTES:\n  \
- Each remote is fetched once per batch.\n  \
- A rebase conflict leaves Git's recoverable state in the worktree.\n  \
- Resolve conflicts with `git rebase --continue` or `git rebase --abort`.\n  \
- --base and --remote override the recorded values and are persisted after success.\n\n\
SEE ALSO:\n  \
agentwt plan sync, agentwt cleanup, agentwt list"
    )]
    Sync(SyncArgs),
    /// Stop the agent running in a session
    #[command(
        visible_alias = "kill",
        display_order = 60,
        long_about = "Stop the agent recorded as running in a session.\n\n\
The recorded PID and platform process identity are verified before signaling, so a reused PID is \
never touched. On Linux, graceful and forced stops use SIGTERM and SIGKILL on the verified process \
group. On Windows, a local named-pipe request sends CTRL_BREAK_EVENT or terminates the Job Object.",
        after_help = "EXAMPLES:\n  \
agentwt stop auth-refactor\n  \
agentwt stop auth-refactor --force",
        after_long_help = "EXAMPLES:\n  \
agentwt stop auth-refactor\n  \
agentwt stop auth-refactor --force\n\n\
NOTES:\n  \
- A stale runner record is cleared without signaling the reused PID.\n  \
- --force escalates to the platform's force-termination mechanism.\n  \
- The session record and worktree are left in place.\n\n\
SEE ALSO:\n  \
agentwt open, agentwt cleanup, agentwt reconcile"
    )]
    Stop(StopArgs),
    /// Merge a session branch into a target branch locally
    #[command(
        visible_alias = "integrate",
        display_order = 55,
        long_about = "Merge a session branch into a target branch in the worktree where the \
target is checked out.\n\n\
The merge is local only. agentwt never pushes, never resolves conflicts, and never rewrites \
history. Use --preview to run `git merge-tree --write-tree`, which detects conflicts without \
touching any working tree.",
        after_help = "EXAMPLES:\n  \
agentwt merge auth-refactor --into main --preview\n  \
agentwt merge auth-refactor --into main\n  \
agentwt push auth-refactor --into main",
        after_long_help = "EXAMPLES:\n  \
agentwt merge auth-refactor --into main --preview\n  \
agentwt merge auth-refactor --into main\n  \
agentwt push auth-refactor --into main\n\n\
NOTES:\n  \
- --preview requires Git 2.38 or newer for `git merge-tree --write-tree`.\n  \
- The merge is refused when the target worktree is dirty or the session agent is running.\n  \
- The target branch must be checked out in a worktree.\n  \
- Conflicts are reported and left in place; agentwt never aborts or resolves them.\n  \
- Pushing is always a separate `agentwt push` action.\n\n\
SEE ALSO:\n  \
agentwt push, agentwt cleanup, agentwt sync"
    )]
    Merge(MergeArgs),
    /// Push a branch to its remote
    #[command(
        display_order = 56,
        long_about = "Push a branch to its remote. This is deliberately separate from merge so \
that a local merge is never published automatically.",
        after_help = "EXAMPLES:\n  \
agentwt push auth-refactor\n  \
agentwt push auth-refactor --into main\n  \
agentwt push auth-refactor --into main --remote upstream",
        after_long_help = "EXAMPLES:\n  \
agentwt push auth-refactor\n  \
agentwt push auth-refactor --into main\n  \
agentwt push auth-refactor --into main --remote upstream\n\n\
NOTES:\n  \
- agentwt never force-pushes.\n  \
- The session agent must not be running.\n\n\
SEE ALSO:\n  \
agentwt merge"
    )]
    Push(PushArgs),
    /// Print recent supervisor log lines for a session
    #[command(
        display_order = 57,
        long_about = "Print the most recent supervisor log lines for a session. Logs record \
process start, PID, exit status, and runner failures. Agent output is written by the agent to \
the terminal it was launched in.",
        after_help = "EXAMPLES:\n  \
agentwt logs auth-refactor\n  \
agentwt logs auth-refactor --lines 50\n  \
agentwt logs auth-refactor --path",
        after_long_help = "EXAMPLES:\n  \
agentwt logs auth-refactor\n  \
agentwt logs auth-refactor --lines 50\n  \
agentwt logs auth-refactor --path\n\n\
NOTES:\n  \
- The log file lives in the agentwt state directory, not in the worktree.\n  \
- --path prints the log file location instead of its contents.\n\n\
SEE ALSO:\n  \
agentwt run, agentwt stop"
    )]
    Logs(LogsArgs),
    /// Show the changes in a session worktree
    #[command(
        display_order = 58,
        long_about = "Show the committed and uncommitted changes in a session worktree \
relative to its recorded base branch.\n\n\
Use --stat for a summary and --name-only for the changed files. Without flags, a unified diff \
is printed.",
        after_help = "EXAMPLES:\n  \
agentwt diff auth-refactor\n  \
agentwt diff auth-refactor --stat\n  \
agentwt diff auth-refactor --name-only",
        after_long_help = "EXAMPLES:\n  \
agentwt diff auth-refactor\n  \
agentwt diff auth-refactor --stat\n  \
agentwt diff auth-refactor --name-only\n\n\
NOTES:\n  \
- The diff is computed against the recorded base branch.\n  \
- Binary files appear as `Binary files differ`.\n\n\
SEE ALSO:\n  \
agentwt list, agentwt merge"
    )]
    Diff(DiffArgs),
    /// Remove a session's worktree and branch
    #[command(
        visible_aliases = ["rm", "remove"],
        display_order = 70,
        long_about = "Remove a session's worktree and branch after confirming that it is safe.\n\n\
Normal cleanup requires a managed, inactive, clean worktree with no in-progress Git operation and \
a branch merged into its recorded remote/base. If the worktree is already missing, the stale \
record is dropped. If the branch cannot be deleted, it is kept and the record is still dropped.",
        after_help = "EXAMPLES:\n  \
agentwt cleanup auth-refactor --dry-run\n  \
agentwt cleanup auth-refactor --yes\n  \
agentwt cleanup --merged --yes\n  \
agentwt cleanup --prune-orphans --yes",
        after_long_help = "EXAMPLES:\n  \
agentwt cleanup auth-refactor --dry-run\n  \
agentwt cleanup auth-refactor --yes\n  \
agentwt cleanup --merged --yes\n  \
agentwt cleanup --prune-orphans --yes\n\n\
NOTES:\n  \
- Mutation requires --yes; --dry-run previews without changing anything.\n  \
- --merged skips sessions that are running, dirty, or unmerged.\n  \
- --keep-branch removes the worktree but keeps the branch.\n  \
- --force-dirty authorizes removal of a dirty worktree.\n  \
- --force-unmerged authorizes deletion of an unmerged branch.\n  \
- --prune-orphans only prunes Git worktree metadata.\n\n\
SEE ALSO:\n  \
agentwt forget, agentwt reconcile, agentwt plan cleanup"
    )]
    Cleanup(CleanupArgs),
    /// Drop a session record without touching Git or the filesystem
    #[command(
        visible_alias = "drop",
        display_order = 80,
        long_about = "Drop a session record from agentwt's state without touching Git or the \
filesystem.\n\n\
Use this when a worktree was removed outside agentwt and the record is left behind. It refuses \
while the agent is running or while the recorded worktree still exists; use `agentwt cleanup` in \
that case. The session branch is left untouched.",
        after_help = "EXAMPLES:\n  \
agentwt forget stale-session\n  \
agentwt forget stale-session --yes",
        after_long_help = "EXAMPLES:\n  \
agentwt forget stale-session\n  \
agentwt forget stale-session --yes\n\n\
NOTES:\n  \
- Only agentwt's state file changes.\n  \
- The branch is never deleted.\n  \
- Use `agentwt cleanup` when the worktree still exists.\n\n\
SEE ALSO:\n  \
agentwt cleanup, agentwt reconcile"
    )]
    Forget(ForgetArgs),
    /// Diagnose repository, terminal, agent, and state problems
    #[command(
        visible_alias = "check",
        display_order = 90,
        long_about = "Diagnose the repository, terminal, agents, recorded worktree paths, Git \
worktree inventory, stale runner records, desktop-session hints on Linux, and long-path \
configuration on Windows.\n\n\
The default operation is read-only. --repair requires --yes and prunes stale Git worktree \
metadata. A non-zero exit status means one or more required integrations or managed records need \
attention.",
        after_help = "EXAMPLES:\n  \
agentwt doctor\n  \
agentwt doctor --repair --yes",
        after_long_help = "EXAMPLES:\n  \
agentwt doctor\n  \
agentwt doctor --repair --yes\n\n\
NOTES:\n  \
- Read-only by default.\n  \
- --repair only prunes stale Git worktree metadata.\n  \
- Use `agentwt reconcile` to drop stale session records.\n\n\
SEE ALSO:\n  \
agentwt reconcile, agentwt gc, agentwt init"
    )]
    Doctor(DoctorArgs),
    /// List configured agent adapters and whether they are installed
    #[command(
        visible_alias = "agent",
        display_order = 95,
        long_about = "List every configured agent adapter, its executable, priority, aliases, and \
whether it is installed.\n\n\
Built-in adapters cover common CLI coding agents. Add any other CLI agent under \
[agents.<name>] in .agentwt.toml. Automatic detection picks the lowest-priority adapter that is \
installed.",
        after_help = "EXAMPLES:\n  \
agentwt agents\n  \
agentwt agents --found\n  \
agentwt agents --json",
        after_long_help = "EXAMPLES:\n  \
agentwt agents\n  \
agentwt agents --found\n  \
agentwt agents --json\n\n\
NOTES:\n  \
- Built-in adapters are available without configuration.\n  \
- Add any CLI agent under [agents.<name>] in .agentwt.toml.\n  \
- Lower priority numbers are preferred by automatic detection.\n  \
- --found hides adapters whose executable is not on PATH.\n\n\
SEE ALSO:\n  \
agentwt start, agentwt doctor, agentwt init"
    )]
    Agents(AgentsArgs),
    /// Emit one structured snapshot for dashboards and scripts
    #[command(
        visible_alias = "snap",
        display_order = 96,
        long_about = "Emit one JSON document containing repository information, managed and \
external worktrees, configured agents, and the doctor report.\n\n\
This is the same data the TUI and local web UI consume. It is read-only. With --pr, pull/merge \
request status is refreshed through `gh` or `glab` before the snapshot is emitted.",
        after_help = "EXAMPLES:\n  \
agentwt snapshot\n  \
agentwt snapshot --pr",
        after_long_help = "EXAMPLES:\n  \
agentwt snapshot\n  \
agentwt snapshot --pr\n\n\
NOTES:\n  \
- Output is JSON on stdout.\n  \
- No state, Git, or filesystem changes are made.\n  \
- --pr requires `gh` or `glab`; missing tools are reported per worktree.\n\n\
SEE ALSO:\n  \
agentwt list, agentwt agents, agentwt doctor"
    )]
    Snapshot(SnapshotArgs),
    /// Open the interactive terminal dashboard
    #[command(
        visible_alias = "tui",
        display_order = 97,
        long_about = "Open an interactive terminal dashboard for the current repository.\n\n\
The dashboard refreshes every second and shows sessions, branches, ahead/behind counts, agent \
status, PR/MR status, configured agents, doctor results, and configuration. Mutating actions run \
the same `agentwt` commands in a subprocess, so their output is captured instead of corrupting \
the screen.",
        after_help = "EXAMPLES:\n  \
agentwt ui",
        after_long_help = "EXAMPLES:\n  \
agentwt ui\n\n\
NOTES:\n  \
- Requires an interactive terminal.\n  \
- Press ? for keybindings.\n  \
- Press p to refresh PR/MR status through `gh` or `glab`.\n  \
- Destructive actions ask for confirmation.\n\n\
SEE ALSO:\n  \
agentwt list, agentwt snapshot, agentwt serve"
    )]
    Ui,
    /// Serve the local web UI and JSON API
    #[command(
        visible_alias = "web",
        display_order = 98,
        long_about = "Start a local HTTP server for the web dashboard and JSON API.\n\n\
The server binds to loopback by default and requires a per-process access token. The token is \
printed in the URL and must be sent in the `X-Agentwt-Token` header for API calls. Mutating \
actions run the same `agentwt` commands in a subprocess.",
        after_help = "EXAMPLES:\n  \
agentwt serve\n  \
agentwt serve --open\n  \
agentwt serve --port 8080",
        after_long_help = "EXAMPLES:\n  \
agentwt serve\n  \
agentwt serve --open\n  \
agentwt serve --port 8080\n\n\
NOTES:\n  \
- Binds to 127.0.0.1 by default.\n  \
- A random access token is generated unless --token is supplied.\n  \
- --open launches the default browser.\n  \
- The frontend is embedded in the binary; no Node runtime is required.\n\n\
SEE ALSO:\n  \
agentwt ui, agentwt snapshot"
    )]
    Serve(ServeArgs),
    /// Reconcile local state with Git and the filesystem
    #[command(
        visible_alias = "repair",
        display_order = 100,
        long_about = "Compare agentwt's state with `git worktree list` and the filesystem.\n\n\
Reports stale runner records, session records whose worktree is missing, worktrees that exist but \
are no longer registered with Git, and unmanaged directories in the worktree container. With \
--drop-stale, missing-worktree records are removed. With --prune, stale Git worktree metadata is \
pruned. A real directory that Git no longer knows about is reported but never dropped.",
        after_help = "EXAMPLES:\n  \
agentwt reconcile\n  \
agentwt reconcile --drop-stale --prune --dry-run\n  \
agentwt reconcile --drop-stale --prune --yes",
        after_long_help = "EXAMPLES:\n  \
agentwt reconcile\n  \
agentwt reconcile --drop-stale --prune --dry-run\n  \
agentwt reconcile --drop-stale --prune --yes\n\n\
NOTES:\n  \
- Without flags, reconcile is read-only.\n  \
- --drop-stale removes records whose worktree is missing; branches are untouched.\n  \
- --prune runs `git worktree prune`.\n  \
- A present but unregistered worktree is reported, not dropped; run `git worktree repair`.\n  \
- A session with a running agent is never dropped.\n\n\
SEE ALSO:\n  \
agentwt gc, agentwt doctor, agentwt cleanup"
    )]
    Reconcile(ReconcileArgs),
    /// Drop stale records and prune stale Git worktree metadata
    #[command(
        visible_alias = "prune",
        display_order = 110,
        long_about = "Shorthand for `agentwt reconcile --drop-stale --prune`.\n\n\
Drops session records whose worktree is missing and prunes stale Git worktree metadata. It never \
deletes branches or arbitrary directories.",
        after_help = "EXAMPLES:\n  \
agentwt gc --dry-run\n  \
agentwt gc --yes",
        after_long_help = "EXAMPLES:\n  \
agentwt gc --dry-run\n  \
agentwt gc --yes\n\n\
NOTES:\n  \
- Equivalent to `agentwt reconcile --drop-stale --prune`.\n  \
- Branches are never deleted.\n  \
- A present but unregistered worktree is reported, not dropped.\n\n\
SEE ALSO:\n  \
agentwt reconcile, agentwt doctor"
    )]
    Gc(GcArgs),
    /// Print a structured plan without changing anything
    #[command(
        visible_alias = "preview",
        display_order = 120,
        long_about = "Print a structured JSON plan for start, sync, or cleanup without changing \
state, Git, or the filesystem.\n\n\
The plan includes the branch, base commit, worktree path, selected agent and terminal, files that \
would be migrated, and the ordered actions. Use it in scripts or before an exceptional --yes \
operation.",
        after_help = "EXAMPLES:\n  \
agentwt plan start auth-refactor --no-launch\n  \
agentwt plan sync auth-refactor\n  \
agentwt plan cleanup auth-refactor",
        after_long_help = "EXAMPLES:\n  \
agentwt plan start auth-refactor --no-launch\n  \
agentwt plan sync auth-refactor\n  \
agentwt plan cleanup auth-refactor\n\n\
NOTES:\n  \
- plan is always read-only.\n  \
- The output is JSON on stdout.\n  \
- plan start performs the same validation as start.\n  \
- plan sync and plan cleanup perform the same safety checks as their commands.\n\n\
SEE ALSO:\n  \
agentwt start, agentwt sync, agentwt cleanup"
    )]
    Plan(PlanArgs),
    /// Print a shell completion script
    #[command(
        visible_alias = "completion",
        display_order = 130,
        long_about = "Print a shell completion script for bash, elvish, fish, powershell, or zsh.\n\n\
Persist the output using the location recommended by your shell and operating system.",
        after_help = "EXAMPLES:\n  \
agentwt completions bash > ~/.local/share/bash-completion/completions/agentwt\n  \
agentwt completions zsh > ~/.zfunc/_agentwt\n  \
agentwt completions fish > ~/.config/fish/completions/agentwt.fish\n  \
agentwt completions powershell | Out-String | Invoke-Expression",
        after_long_help = "EXAMPLES:\n  \
agentwt completions bash > ~/.local/share/bash-completion/completions/agentwt\n  \
agentwt completions zsh > ~/.zfunc/_agentwt\n  \
agentwt completions fish > ~/.config/fish/completions/agentwt.fish\n  \
agentwt completions powershell | Out-String | Invoke-Expression\n\n\
NOTES:\n  \
- Completions are generated from the same command definitions as --help.\n  \
- Reinstall completions after upgrading agentwt.\n\n\
SEE ALSO:\n  \
agentwt --help"
    )]
    Completions(CompletionsArgs),
    #[command(name = "_run", hide = true)]
    Run(RunArgs),
}

#[derive(Debug, Args)]
pub struct InitArgs {
    /// Write user configuration instead of repository configuration
    #[arg(short = 'g', long)]
    pub global: bool,
    /// Show what would be written without writing it
    #[arg(short = 'n', long)]
    pub dry_run: bool,
    /// Accepted for compatibility; `init` never overwrites an existing file
    #[arg(short = 'y', long)]
    pub yes: bool,
}

#[derive(Debug, Args)]
pub struct StartArgs {
    /// Session name; also used for the branch and directory name
    #[arg(value_name = "NAME")]
    pub name: String,
    /// Branch or commit to start from (default: the current branch)
    #[arg(short = 'b', long, value_name = "REF")]
    pub base: Option<String>,
    /// Remote to record for later sync and cleanup (default: origin)
    #[arg(short = 'r', long, value_name = "REMOTE")]
    pub remote: Option<String>,
    /// Agent adapter to launch (default: auto-detect by priority; see `agentwt agents`)
    #[arg(short = 'a', long, value_name = "ADAPTER")]
    pub agent: Option<String>,
    /// Terminal adapter to use for this session
    #[arg(short = 't', long, value_name = "ADAPTER")]
    pub terminal: Option<String>,
    /// Create the worktree without opening a terminal
    #[arg(short = 'N', long)]
    pub no_launch: bool,
    /// Initial prompt passed to the agent as its first positional argument
    #[arg(long, value_name = "PROMPT")]
    pub prompt: Option<String>,
    /// Allow uncommitted changes in the source worktree
    #[arg(long)]
    pub allow_dirty: bool,
    /// Show what would be created without creating it
    #[arg(short = 'n', long)]
    pub dry_run: bool,
    /// Arguments forwarded to the agent after `--`
    #[arg(last = true, allow_hyphen_values = true, value_name = "AGENT_ARGS")]
    pub agent_args: Vec<String>,
}

#[derive(Debug, Args)]
pub struct ListArgs {
    /// Emit structured JSON instead of a table
    #[arg(short = 'j', long)]
    pub json: bool,
    /// Include Git worktrees that agentwt does not manage
    #[arg(short = 'a', long)]
    pub all: bool,
    /// Check whether each worktree is clean (slower)
    #[arg(short = 's', long)]
    pub status: bool,
    /// Include pull/merge request status (requires `gh` or `glab`)
    #[arg(long)]
    pub pr: bool,
}

#[derive(Debug, Args)]
pub struct OpenArgs {
    /// Session name
    #[arg(value_name = "NAME")]
    pub name: String,
    /// Launch the session's agent instead of a plain shell
    #[arg(short = 'a', long)]
    pub agent: bool,
    /// Arguments forwarded to the agent after `--`
    #[arg(last = true, allow_hyphen_values = true, value_name = "AGENT_ARGS")]
    pub agent_args: Vec<String>,
}

#[derive(Debug, Args)]
pub struct SyncArgs {
    /// Session name to synchronize
    #[arg(value_name = "NAME")]
    pub name: Option<String>,
    /// Synchronize every managed session
    #[arg(short = 'a', long, conflicts_with = "name")]
    pub all: bool,
    /// Override the recorded base branch
    #[arg(short = 'b', long, value_name = "BRANCH")]
    pub base: Option<String>,
    /// Override the recorded remote
    #[arg(short = 'r', long, value_name = "REMOTE")]
    pub remote: Option<String>,
    /// Show what would be fetched and rebased without doing it
    #[arg(short = 'n', long)]
    pub dry_run: bool,
}

#[derive(Debug, Args)]
pub struct StopArgs {
    /// Session name
    #[arg(value_name = "NAME")]
    pub name: String,
    /// Force-terminate instead of requesting a graceful stop
    #[arg(short = 'f', long)]
    pub force: bool,
}

#[derive(Debug, Args)]
pub struct CleanupArgs {
    /// Session name to remove
    #[arg(value_name = "NAME")]
    pub name: Option<String>,
    /// Remove every session whose branch is already merged
    #[arg(short = 'm', long)]
    pub merged: bool,
    /// Prune stale Git worktree metadata only
    #[arg(short = 'p', long)]
    pub prune_orphans: bool,
    /// Remove the worktree but keep the branch
    #[arg(short = 'k', long)]
    pub keep_branch: bool,
    /// Remove the branch even if it is not merged
    #[arg(short = 'U', long)]
    pub force_unmerged: bool,
    /// Remove the worktree even if it has uncommitted changes
    #[arg(short = 'D', long)]
    pub force_dirty: bool,
    /// Stop a running agent for this session, then remove it
    #[arg(long)]
    pub stop: bool,
    /// Throw the session away: implies --stop, --force-dirty, and --force-unmerged
    #[arg(long)]
    pub discard: bool,
    /// Skip the confirmation prompt
    #[arg(short = 'y', long)]
    pub yes: bool,
    /// Show what would be removed without removing it
    #[arg(short = 'n', long)]
    pub dry_run: bool,
}

#[derive(Debug, Args)]
pub struct ForgetArgs {
    /// Session name to drop from agentwt's state
    #[arg(value_name = "NAME")]
    pub name: String,
    /// Skip the confirmation prompt
    #[arg(short = 'y', long)]
    pub yes: bool,
}

#[derive(Debug, Args)]
pub struct DoctorArgs {
    /// Prune stale Git worktree metadata
    #[arg(short = 'r', long)]
    pub repair: bool,
    /// Skip the confirmation prompt for --repair
    #[arg(short = 'y', long)]
    pub yes: bool,
}

#[derive(Debug, Args)]
pub struct AgentsArgs {
    /// Emit structured JSON
    #[arg(short = 'j', long)]
    pub json: bool,
    /// Only show agents found on PATH
    #[arg(short = 'f', long)]
    pub found: bool,
}

#[derive(Debug, Args)]
pub struct SnapshotArgs {
    /// Refresh pull/merge request status before emitting the snapshot
    #[arg(long)]
    pub pr: bool,
}

#[derive(Debug, Args)]
pub struct ServeArgs {
    /// Port to listen on
    #[arg(short = 'p', long, default_value_t = 7878)]
    pub port: u16,
    /// Address to bind
    #[arg(long, default_value = "127.0.0.1")]
    pub host: String,
    /// Open the default browser after starting
    #[arg(short = 'o', long)]
    pub open: bool,
    /// Use a fixed access token instead of a generated one
    #[arg(long, value_name = "TOKEN")]
    pub token: Option<String>,
    /// Allow an extra browser origin to call the API (repeatable), such as a
    /// Vite dev server at http://localhost:5173
    #[arg(long = "allow-origin", value_name = "ORIGIN")]
    pub allow_origin: Vec<String>,
    /// Print the URL of a server that is already running, then exit
    #[arg(long)]
    pub status: bool,
}

#[derive(Debug, Args)]
pub struct ReconcileArgs {
    /// Drop session records whose worktree no longer exists
    #[arg(short = 'd', long)]
    pub drop_stale: bool,
    /// Prune stale Git worktree metadata
    #[arg(short = 'p', long)]
    pub prune: bool,
    /// Skip the confirmation prompt
    #[arg(short = 'y', long)]
    pub yes: bool,
    /// Show what would change without changing it
    #[arg(short = 'n', long)]
    pub dry_run: bool,
}

#[derive(Debug, Args)]
pub struct GcArgs {
    /// Skip the confirmation prompt
    #[arg(short = 'y', long)]
    pub yes: bool,
    /// Show what would change without changing it
    #[arg(short = 'n', long)]
    pub dry_run: bool,
}

#[derive(Debug, Args)]
#[command(subcommand_help_heading = "COMMANDS", arg_required_else_help = true)]
pub struct PlanArgs {
    #[command(subcommand)]
    pub action: PlanAction,
}

#[derive(Debug, Subcommand)]
pub enum PlanAction {
    /// Preview session creation
    #[command(
        display_order = 10,
        long_about = "Preview the branch, worktree path, base commit, selected agent and \
terminal, files that would be migrated, and ordered actions for `agentwt start`.\n\n\
This is read-only: no branch, worktree, or session record is created.",
        after_help = "EXAMPLES:\n  \
agentwt plan start auth-refactor --no-launch\n  \
agentwt plan start payment-tests --agent codex",
        after_long_help = "EXAMPLES:\n  \
agentwt plan start auth-refactor --no-launch\n  \
agentwt plan start payment-tests --agent codex\n\n\
NOTES:\n  \
- Performs the same validation as `agentwt start`.\n  \
- Output is JSON on stdout.\n  \
- No state, Git, or filesystem changes are made.\n\n\
SEE ALSO:\n  \
agentwt start"
    )]
    Start(StartArgs),
    /// Preview synchronization
    #[command(
        display_order = 20,
        long_about = "Preview the fetch and rebase actions for `agentwt sync`.\n\n\
This is read-only: no fetch, rebase, or state change is performed.",
        after_help = "EXAMPLES:\n  \
agentwt plan sync auth-refactor\n  \
agentwt plan sync --all",
        after_long_help = "EXAMPLES:\n  \
agentwt plan sync auth-refactor\n  \
agentwt plan sync --all\n\n\
NOTES:\n  \
- Performs the same safety checks as `agentwt sync`.\n  \
- Output is JSON on stdout.\n  \
- No fetch, rebase, or state change is performed.\n\n\
SEE ALSO:\n  \
agentwt sync"
    )]
    Sync(SyncArgs),
    /// Preview cleanup
    #[command(
        display_order = 30,
        long_about = "Preview the worktree and branch removals for `agentwt cleanup`.\n\n\
This is read-only: no worktree, branch, or state change is performed.",
        after_help = "EXAMPLES:\n  \
agentwt plan cleanup auth-refactor\n  \
agentwt plan cleanup --merged",
        after_long_help = "EXAMPLES:\n  \
agentwt plan cleanup auth-refactor\n  \
agentwt plan cleanup --merged\n\n\
NOTES:\n  \
- Performs the same safety checks as `agentwt cleanup`.\n  \
- Output is JSON on stdout.\n  \
- No worktree, branch, or state change is performed.\n\n\
SEE ALSO:\n  \
agentwt cleanup"
    )]
    Cleanup(CleanupArgs),
}

#[derive(Debug, Args)]
pub struct MergeArgs {
    /// Session name whose branch is merged
    #[arg(value_name = "NAME")]
    pub name: String,
    /// Branch that receives the merge (default: the session's recorded base)
    #[arg(short = 'i', long = "into", value_name = "BRANCH")]
    pub into: Option<String>,
    /// Only preview the merge; changes nothing
    #[arg(short = 'p', long)]
    pub preview: bool,
}

#[derive(Debug, Args)]
pub struct PushArgs {
    /// Session name whose branch is pushed
    #[arg(value_name = "NAME")]
    pub name: String,
    /// Branch to push instead of the session branch
    #[arg(short = 'i', long = "into", value_name = "BRANCH")]
    pub into: Option<String>,
    /// Remote to push to (default: the session's recorded remote)
    #[arg(short = 'r', long, value_name = "REMOTE")]
    pub remote: Option<String>,
}

#[derive(Debug, Args)]
pub struct LogsArgs {
    /// Session name
    #[arg(value_name = "NAME")]
    pub name: String,
    /// Number of trailing lines to print
    #[arg(short = 'n', long, default_value_t = 200, value_name = "COUNT")]
    pub lines: usize,
    /// Print the log file path instead of its contents
    #[arg(short = 'p', long)]
    pub path: bool,
}

#[derive(Debug, Args)]
pub struct DiffArgs {
    /// Session name
    #[arg(value_name = "NAME")]
    pub name: String,
    /// Print a diffstat instead of the full patch
    #[arg(short = 's', long)]
    pub stat: bool,
    /// Print only the changed file names
    #[arg(short = 'n', long)]
    pub name_only: bool,
}

#[derive(Debug, Args)]
pub struct RunArgs {
    pub session_id: String,
    #[arg(last = true, allow_hyphen_values = true)]
    pub agent_args: Vec<String>,
}

#[derive(Debug, Args)]
pub struct CompletionsArgs {
    /// Shell to generate completions for
    #[arg(value_enum, value_name = "SHELL")]
    pub shell: clap_complete::Shell,
}

pub fn run(cli: Cli) -> Result<()> {
    if let Command::Completions(args) = &cli.command {
        clap_complete::generate(
            args.shell,
            &mut Cli::command(),
            "agentwt",
            &mut std::io::stdout(),
        );
        return Ok(());
    }
    // `serve --status` reports on servers across every repository, so it must
    // work outside a repository. Handle it before discovery, which would
    // otherwise fail with "not inside a Git repository".
    if let Command::Serve(args) = &cli.command
        && args.status
    {
        return crate::web::serve_status();
    }
    let service = Service::discover(cli.git, Duration::from_secs(cli.lock_timeout))?;
    match cli.command {
        Command::Init(a) => service.init(a),
        Command::Start(a) => service.start(a),
        Command::List(a) => service.list(a),
        Command::Open(a) => service.open(a),
        Command::Sync(a) => service.sync(a),
        Command::Stop(a) => service.stop(a),
        Command::Cleanup(a) => service.cleanup(a),
        Command::Forget(a) => service.forget(a),
        Command::Doctor(a) => service.doctor(a),
        Command::Agents(a) => service.agents(a),
        Command::Snapshot(a) => service.snapshot_command(a),
        Command::Merge(a) => service.merge(a),
        Command::Push(a) => service.push(a),
        Command::Logs(a) => service.logs(a),
        Command::Diff(a) => service.diff_command(a),
        Command::Ui => crate::tui::run(service),
        Command::Serve(a) => crate::web::serve(service, a),
        Command::Reconcile(a) => service.reconcile(a),
        Command::Gc(a) => service.gc(a),
        Command::Plan(a) => service.plan(a),
        Command::Completions(_) => unreachable!(),
        Command::Run(a) => service.run_agent(a),
    }
}
