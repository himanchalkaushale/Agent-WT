use std::{
    collections::{HashMap, HashSet},
    ffi::OsString,
    fs,
    path::{Component, Path, PathBuf},
    sync::Mutex,
    time::{Duration, Instant},
};

use serde::Serialize;

use crate::{
    Error, Result,
    agent::resolve_agent_executable,
    api::{
        AgentInfo, BatchStartItem, BatchStartResult, DiffFile, DiffResult, DoctorReport, LogsView,
        MergePreview, PrLookup, RepoInfo, Snapshot, WorktreeInfo,
    },
    cli::{
        AgentsArgs, CleanupArgs, DiffArgs, DoctorArgs, ForgetArgs, GcArgs, InitArgs, ListArgs,
        LogsArgs, MergeArgs, OpenArgs, PlanAction, PlanArgs, PushArgs, ReconcileArgs, RunArgs,
        SnapshotArgs, StartArgs, StopArgs, SyncArgs,
    },
    config::{self, Config},
    git::{Git, GitBackend, WorktreeRecord},
    migration::{ConfigMigrator, LocalConfigMigrator},
    state::{NativePath, RepositoryState, RepositoryStore, SessionRecord, StateStore, now},
    terminal::{NativeTerminal, TerminalLauncher},
};

const PR_CACHE_TTL: Duration = Duration::from_secs(30);

pub struct Service {
    git: Git,
    repo: Repository,
    config: Config,
    store: RepositoryStore,
    lock_timeout: Duration,
    pr_cache: Mutex<HashMap<String, PrCacheEntry>>,
}
struct Repository {
    main_root: PathBuf,
    common_dir: PathBuf,
    name: String,
}

struct PrCacheEntry {
    at: Instant,
    lookup: PrLookup,
}

#[derive(Serialize)]
struct StartPlan {
    session: String,
    branch: String,
    base_branch: String,
    base_commit: String,
    path: String,
    remote: String,
    agent: String,
    terminal: String,
    agent_args: Vec<String>,
    migrate: Vec<String>,
    actions: Vec<String>,
}

#[derive(Serialize)]
struct SyncPlan {
    sessions: Vec<SyncItem>,
    actions: Vec<String>,
}

#[derive(Serialize)]
struct SyncItem {
    session: String,
    remote: String,
    base: String,
}

#[derive(Serialize)]
struct CleanupPlan {
    sessions: Vec<CleanupItem>,
    actions: Vec<String>,
    /// Sessions whose agent was stopped because `--stop` was supplied.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    stopped: Vec<String>,
}

#[derive(Serialize)]
struct CleanupItem {
    session: String,
}

impl Service {
    pub fn discover(git_executable: Option<PathBuf>, lock_timeout: Duration) -> Result<Self> {
        let git = Git::new(git_executable);
        let cwd = std::env::current_dir()?;
        let inside = git
            .text(&cwd, &["rev-parse", "--is-inside-work-tree"])
            .map_err(|e| match e {
                // Only a genuine "not a repository" message becomes NotRepository.
                // Anything else (dubious ownership, a broken .git, a missing
                // executable) is surfaced verbatim so the user can act on it.
                Error::Git { ref stderr, .. } if is_not_a_repository(stderr) => {
                    Error::NotRepository
                }
                x => x,
            })?;
        if inside != "true" {
            return Err(Error::NotRepository);
        }
        let common_raw = git.text(
            &cwd,
            &["rev-parse", "--path-format=absolute", "--git-common-dir"],
        )?;
        let common_dir = crate::platform::canonicalize(&PathBuf::from(common_raw))?;
        let worktrees = git.worktrees(&cwd)?;
        let main_root = worktrees.first().ok_or(Error::NotRepository)?.path.clone();
        let main_root = crate::platform::canonicalize(&main_root)?;
        let name = main_root
            .file_name()
            .and_then(|s| s.to_str())
            .ok_or_else(|| Error::Safety("repository directory name is not Unicode".into()))?
            .to_owned();
        let config = Config::load(&main_root)?;
        let store = RepositoryStore::new(&common_dir)?;
        Ok(Self {
            git,
            repo: Repository {
                main_root,
                common_dir,
                name,
            },
            config,
            store,
            lock_timeout,
            pr_cache: Mutex::new(HashMap::new()),
        })
    }

    pub fn init(&self, args: InitArgs) -> Result<()> {
        let terminal = NativeTerminal::from_config(&self.config, None)?;
        println!("repository: {}", self.repo.main_root.display());
        println!("git common directory: {}", self.repo.common_dir.display());
        println!("platform: {}", std::env::consts::OS);
        println!("terminal: {}", terminal.executable().unwrap_or("none"));
        let mut found = vec![];
        let mut missing = vec![];
        for name in self.config.agents.keys() {
            let spec = self.config.agent(name)?;
            if resolve_agent_executable(&spec).is_some() {
                found.push(spec.name);
            } else {
                missing.push(spec.name);
            }
        }
        println!(
            "agents found: {}",
            if found.is_empty() {
                "none".to_owned()
            } else {
                found.join(", ")
            }
        );
        if !missing.is_empty() {
            println!("agents not found: {}", missing.join(", "));
        }
        let path = if args.global {
            config::user_config_path()
                .ok_or_else(|| Error::Config("cannot determine user config path".into()))?
        } else {
            self.repo.main_root.join(".agentwt.toml")
        };
        if path.exists() {
            println!("configuration already exists: {}", path.display());
            return Ok(());
        }
        if args.dry_run {
            println!("would write: {}", path.display());
            return Ok(());
        }
        // `init` only creates a file that does not exist yet, so there is
        // nothing destructive to confirm. `--dry-run` is the way to preview,
        // and an existing configuration is never overwritten.
        crate::platform::ensure_parent(&path)?;
        fs::write(
            &path,
            "branch_prefix = \"agent/\"\ndefault_agent = \"auto\"\ndefault_remote = \"origin\"\n\n[terminal]\nkind = \"auto\"\n\n# Built-in adapters are available without configuration:\n# pi, codex, claude, aider, cursor-agent, gemini, opencode, goose, amp,\n# copilot, qwen, crush, droid, openhands, gptme, aichat, mods, sgpt,\n# llm, fabric, open-interpreter\n#\n# Add any CLI agent:\n# [agents.my-agent]\n# executable = \"my-agent\"\n# args = [\"--flag\"]\n# env = { MY_AGENT_MODEL = \"...\" }\n# workdir = \"packages/app\"\n# priority = 50\n# aliases = [\"my\"]\n# detect = [\"my-agent\", \"my-agent-cli\"]\n",
        )?;
        println!("wrote: {}", path.display());
        Ok(())
    }

    pub fn start(&self, args: StartArgs) -> Result<()> {
        validate_name(&args.name)?;
        // Hold a name lock across the long creation steps. The repository lock
        // is only taken for the short state reads and writes around them.
        let _name_lock = self.store.name_lock(&args.name, self.lock_timeout)?;
        // A repository with no commits cannot branch. Create the first commit
        // for the user instead of making them run two Git commands first. A
        // dry run and an explicit --base stay read-only.
        if !args.dry_run && args.base.is_none() {
            self.ensure_initial_commit()?;
        }
        let plan = {
            let _lock = self.store.lock_with_timeout(self.lock_timeout)?;
            let state = self.store.load()?;
            self.prepare_start(&args, &state)?
        };
        println!(
            "create {} on {} at {}",
            plan.branch, plan.base_commit, plan.path
        );
        if args.dry_run {
            return Ok(());
        }
        let target = PathBuf::from(&plan.path);
        let container = self.container_path()?;
        crate::platform::ensure_private_dir(&container)?;
        let add = vec![
            OsString::from("worktree"),
            "add".into(),
            "-b".into(),
            plan.branch.clone().into(),
            target.as_os_str().into(),
            plan.base_commit.clone().into(),
        ];
        if let Err(error) = self.git.run(&self.repo.main_root, &add) {
            // `git worktree add -b` may have failed because the branch already
            // exists. Never delete a branch we did not create.
            self.rollback_start(&target, &plan.branch, false);
            return Err(error);
        }
        let migrated =
            match (LocalConfigMigrator { git: &self.git }).migrate(&self.repo.main_root, &target) {
                Ok(v) => v,
                Err(e) => {
                    self.rollback_start(&target, &plan.branch, true);
                    return Err(e);
                }
            };
        let canonical = match crate::platform::canonicalize(&target) {
            Ok(path) => path,
            Err(error) => {
                for p in migrated.iter().rev() {
                    let _ = fs::remove_file(p);
                }
                self.rollback_start(&target, &plan.branch, true);
                return Err(error);
            }
        };
        let id = make_id(&self.repo.common_dir, &args.name);
        let record = SessionRecord {
            id: id.clone(),
            slug: args.name.clone(),
            path: NativePath::new(&canonical),
            branch: plan.branch.clone(),
            base_branch: plan.base_branch.clone(),
            remote: plan.remote.clone(),
            base_commit: plan.base_commit.clone(),
            platform: std::env::consts::OS.into(),
            agent: plan.agent.clone(),
            agent_args: plan.agent_args.clone(),
            prompt: args.prompt.clone(),
            terminal: Some(plan.terminal.clone()),
            created_at: now(),
            last_sync_at: None,
            runner_pid: None,
            process_identity: None,
            migrated_paths: migrated.iter().map(|p| NativePath::new(p)).collect(),
            last_result: "created".into(),
        };
        {
            let _lock = self.store.lock_with_timeout(self.lock_timeout)?;
            let mut state = self.store.load()?;
            if session_index(&state, &args.name).is_some() {
                for p in migrated.iter().rev() {
                    let _ = fs::remove_file(p);
                }
                self.rollback_start(&target, &plan.branch, true);
                return Err(Error::SessionExists(args.name));
            }
            state.sessions.push(record);
            if let Err(e) = self.store.save(&state) {
                for p in migrated.iter().rev() {
                    let _ = fs::remove_file(p);
                }
                self.rollback_start(&target, &plan.branch, true);
                return Err(e);
            }
        }
        if !args.no_launch {
            let terminal = NativeTerminal::from_config(&self.config, Some(&plan.terminal))?;
            if let Err(e) = terminal.launch(&target, &args.name, Some(&id), &plan.agent_args) {
                eprintln!("worktree was created, but terminal launch failed: {e}");
                eprintln!(
                    "run `agentwt open {}` or cd to {}",
                    args.name,
                    target.display()
                );
                return Ok(());
            }
        }
        println!("started {} at {}", args.name, target.display());
        Ok(())
    }

    fn prepare_start(&self, args: &StartArgs, state: &RepositoryState) -> Result<StartPlan> {
        if session_index(state, &args.name).is_some() {
            return Err(Error::SessionExists(args.name.clone()));
        }
        // A repository without commits cannot branch from anything. Check this
        // first so the message explains the real problem: on an empty repo the
        // working tree is always "dirty", and reporting that would send the
        // user down the wrong path.
        if !self.has_commits()? && args.base.is_none() {
            return Err(Error::Safety(
                "repository has no commits yet; run `agentwt start <name>` to create an \
initial commit automatically, make one yourself (git add -A && git commit -m \"initial\"), \
or pass --base <REF>"
                    .into(),
            ));
        }
        if !args.allow_dirty {
            ensure_clean(&self.git, &self.repo.main_root)?;
        }
        let branch = format!("{}{}", self.config.branch_prefix, args.name);
        if !self.git.success(
            &self.repo.main_root,
            &[
                "check-ref-format".into(),
                "--branch".into(),
                branch.clone().into(),
            ],
        )? {
            return Err(Error::InvalidName(
                args.name.clone(),
                "would create an invalid Git branch".into(),
            ));
        }
        if !self
            .git
            .command(&self.repo.main_root, &["branch", "--list", &branch])?
            .is_empty()
        {
            return Err(Error::Safety(format!("branch `{branch}` already exists")));
        }
        let base_branch = match &args.base {
            Some(b) => b.clone(),
            None => self
                .git
                .text(
                    &self.repo.main_root,
                    &["symbolic-ref", "--quiet", "--short", "HEAD"],
                )
                .map_err(|_| Error::Safety("HEAD is detached; provide --base".into()))?,
        };
        let base_commit = self.git.text(
            &self.repo.main_root,
            &[
                "rev-parse",
                "--verify",
                &format!("{base_branch}^{{commit}}"),
            ],
        )?;
        let container = self.container_path()?;
        let target = container.join(&args.name);
        if target.exists() {
            return Err(Error::Safety(format!(
                "destination already exists: {}",
                target.display()
            )));
        }
        let inventory = self.git.worktrees(&self.repo.main_root)?;
        ensure_target_safe(&target, &inventory)?;
        let remote = args
            .remote
            .clone()
            .unwrap_or_else(|| self.config.default_remote.clone());
        let agent = self.resolve_agent(args.agent.as_deref())?;
        let agent_args = effective_agent_args(args);
        let terminal = NativeTerminal::from_config(&self.config, args.terminal.as_deref())?;
        let migrate = (LocalConfigMigrator { git: &self.git }).discover(&self.repo.main_root)?;
        let mut actions = vec![
            format!("create branch {branch} at {base_commit}"),
            format!("create worktree {}", target.display()),
        ];
        if !migrate.is_empty() {
            actions.push(format!(
                "migrate {} local configuration file(s)",
                migrate.len()
            ));
        }
        actions.push("write session record".into());
        if !args.no_launch {
            actions.push(format!("launch {agent} in {}", terminal.kind()));
        }
        Ok(StartPlan {
            session: args.name.clone(),
            branch,
            base_branch,
            base_commit,
            path: target.display().to_string(),
            remote,
            agent,
            terminal: terminal.kind().to_owned(),
            agent_args,
            migrate: migrate.iter().map(|p| p.display().to_string()).collect(),
            actions,
        })
    }

    fn rollback_start(&self, target: &Path, branch: &str, delete_branch: bool) {
        let _ = self.git.run(
            &self.repo.main_root,
            &[
                "worktree".into(),
                "remove".into(),
                "--force".into(),
                target.as_os_str().into(),
            ],
        );
        if delete_branch {
            let _ = self.git.run(
                &self.repo.main_root,
                &["branch".into(), "-D".into(), branch.into()],
            );
        }
    }

    /// Absolute path of the main worktree.
    pub fn repo_root(&self) -> &Path {
        &self.repo.main_root
    }

    /// Directory name of the main worktree.
    pub fn repo_name(&self) -> &str {
        &self.repo.name
    }

    /// Git executable used by this service.
    pub fn git_executable(&self) -> &std::ffi::OsStr {
        self.git.executable()
    }

    /// Lock timeout used by this service, in seconds.
    pub fn lock_timeout_secs(&self) -> u64 {
        self.lock_timeout.as_secs()
    }

    /// Directory that holds this repository's agentwt state.
    pub fn state_dir(&self) -> &Path {
        self.store.dir()
    }

    /// Repository-level information for dashboards.
    pub fn repo_info(&self) -> Result<RepoInfo> {
        let base_branch = self
            .git
            .text(&self.repo.main_root, &["rev-parse", "--abbrev-ref", "HEAD"])
            .ok()
            .filter(|branch| branch != "HEAD");
        let remote = self
            .git
            .text(&self.repo.main_root, &["remote"])
            .ok()
            .and_then(|text| {
                let remotes: Vec<&str> = text
                    .lines()
                    .map(str::trim)
                    .filter(|line| !line.is_empty())
                    .collect();
                if remotes.contains(&self.config.default_remote.as_str()) {
                    Some(self.config.default_remote.clone())
                } else {
                    remotes.first().map(|remote| (*remote).to_owned())
                }
            });
        Ok(RepoInfo {
            name: self.repo.name.clone(),
            root: self.repo.main_root.display().to_string(),
            common_dir: self.repo.common_dir.display().to_string(),
            base_branch,
            remote,
        })
    }

    /// Managed sessions, optionally including external Git worktrees.
    ///
    /// `detailed` enables the slower clean check and ahead/behind counts.
    /// PR data comes from the in-memory cache only; call `pr_statuses` to
    /// refresh it.
    pub fn worktrees(&self, include_external: bool, detailed: bool) -> Result<Vec<WorktreeInfo>> {
        let state = self.store.load()?;
        let inventory = self.git.worktrees(&self.repo.main_root)?;
        let mut rows = vec![];
        let mut known = HashSet::new();
        for s in &state.sessions {
            let path = s.path.to_path()?;
            known.insert(path_key(
                &crate::platform::canonicalize(&path).unwrap_or_else(|_| path.clone()),
            ));
            let git_w = inventory.iter().find(|w| same_path(&w.path, &path));
            let clean = detailed.then(|| ensure_clean(&self.git, &path).is_ok());
            let (ahead, behind) = if detailed {
                self.ahead_behind(&path, &s.base_branch, &s.branch, &s.remote)
                    .map(|(ahead, behind)| (Some(ahead), Some(behind)))
                    .unwrap_or((None, None))
            } else {
                (None, None)
            };
            let cached = self.cached_pr(&s.id);
            rows.push(WorktreeInfo {
                id: s.id.clone(),
                name: s.slug.clone(),
                managed: true,
                platform: s.platform.clone(),
                branch: git_w
                    .and_then(|w| w.branch.clone())
                    .or_else(|| Some(s.branch.clone())),
                base: Some(s.base_branch.clone()),
                path: path.display().to_string(),
                present: path.is_dir(),
                clean,
                agent_status: if effective_runner_pid(s).is_some() {
                    "running".into()
                } else if s.runner_pid.is_some() {
                    "stale-runner".into()
                } else if s.last_result == "running" {
                    // The record stopped pointing at a live process but nobody
                    // cleared the status. Report the truth immediately instead
                    // of showing `running` for a session whose terminal is gone.
                    RUNNER_GONE.into()
                } else {
                    s.last_result.clone()
                },
                agent: Some(s.agent.clone()),
                head: git_w.and_then(|w| w.head.clone()),
                ahead,
                behind,
                created_at: Some(s.created_at),
                last_sync_at: s.last_sync_at,
                last_commit_at: last_commit_at(&self.git, &path),
                last_result: Some(s.last_result.clone()),
                pr: cached.as_ref().and_then(|lookup| lookup.status.clone()),
                pr_reason: cached.and_then(|lookup| lookup.reason),
            });
        }
        if include_external {
            for w in inventory {
                let key = path_key(
                    &crate::platform::canonicalize(&w.path).unwrap_or_else(|_| w.path.clone()),
                );
                if !known.contains(&key) {
                    rows.push(WorktreeInfo {
                        id: String::new(),
                        name: "external".into(),
                        managed: false,
                        platform: std::env::consts::OS.into(),
                        branch: w.branch,
                        base: None,
                        path: w.path.display().to_string(),
                        present: true,
                        clean: detailed.then(|| ensure_clean(&self.git, &w.path).is_ok()),
                        agent_status: "external".into(),
                        agent: None,
                        head: w.head,
                        ahead: None,
                        behind: None,
                        created_at: None,
                        last_sync_at: None,
                        last_commit_at: last_commit_at(&self.git, &w.path),
                        last_result: None,
                        pr: None,
                        pr_reason: None,
                    });
                }
            }
        }
        Ok(rows)
    }

    /// Configured agent adapters, sorted by priority.
    pub fn agents_data(&self, found_only: bool) -> Result<Vec<AgentInfo>> {
        let mut agents: Vec<_> = self.config.agents.iter().collect();
        agents.sort_by_key(|(_, agent)| agent.priority);
        let mut rows = vec![];
        for (name, _) in agents {
            let spec = self.config.agent(name)?;
            let resolved = resolve_agent_executable(&spec);
            let available = resolved.is_some();
            if found_only && !available {
                continue;
            }
            rows.push(AgentInfo {
                name: spec.name,
                executable: spec.executable,
                resolved: resolved.map(|path| path.display().to_string()),
                available,
                priority: spec.priority,
                aliases: spec.aliases,
                workdir: spec.workdir,
                env_keys: spec.env.keys().cloned().collect(),
            });
        }
        Ok(rows)
    }

    /// Structured doctor report. Does not repair anything.
    pub fn doctor_data(&self) -> Result<DoctorReport> {
        let state = self.store.load()?;
        let inventory = self.git.worktrees(&self.repo.main_root)?;
        let terminal = NativeTerminal::from_config(&self.config, None)?;
        let agents = self.agents_data(false)?;
        let agents_found: Vec<AgentInfo> = agents
            .iter()
            .filter(|agent| agent.available)
            .cloned()
            .collect();
        let agents_missing: Vec<String> = agents
            .iter()
            .filter(|agent| !agent.available)
            .map(|agent| agent.name.clone())
            .collect();
        let mut issues = vec![];
        if !terminal.available() {
            issues.push(format!(
                "missing terminal: {}",
                terminal.executable().unwrap_or("none")
            ));
        }
        let selected_agent = match self.resolve_agent(None) {
            Ok(name) => Some(name),
            Err(error) => {
                issues.push(format!("missing usable default agent: {error}"));
                None
            }
        };
        for s in &state.sessions {
            let path = s.path.to_path()?;
            if !path.exists() || !inventory.iter().any(|w| same_path(&w.path, &path)) {
                issues.push(format!("stale session {}: {}", s.slug, path.display()));
            }
            if s.runner_pid.is_some() && effective_runner_pid(s).is_none() {
                issues.push(format!(
                    "stale runner record for {}: run `agentwt stop {}`",
                    s.slug, s.slug
                ));
            }
        }
        let mut warnings = vec![];
        #[cfg(windows)]
        {
            let long = self
                .git
                .text(&self.repo.main_root, &["config", "--get", "core.longpaths"])
                .unwrap_or_default();
            if long != "true" {
                warnings.push("Git core.longpaths is not enabled".into());
            }
        }
        #[cfg(target_os = "linux")]
        if std::env::var_os("DISPLAY").is_none() && std::env::var_os("WAYLAND_DISPLAY").is_none() {
            warnings.push("no graphical desktop session detected".into());
        }
        Ok(DoctorReport {
            repository: self.repo.main_root.display().to_string(),
            terminal: terminal
                .available()
                .then(|| terminal.executable().unwrap_or("none").to_owned()),
            agents_found,
            agents_missing,
            selected_agent,
            warnings,
            issues,
        })
    }

    /// One call for dashboards. PR data is cache-only.
    ///
    /// Before building the view, runners whose process has finished are
    /// reaped and the result is saved. Closing an agent's terminal kills the
    /// supervisor without giving it a chance to clear itself, so without this
    /// a dashboard would keep showing a finished agent as running until the
    /// user happened to run `reconcile`. Both the TUI and the web UI refresh
    /// through here, so the stale state disappears as soon as either one polls.
    pub fn snapshot(&self) -> Result<Snapshot> {
        self.reap_finished_runners()?;
        Ok(Snapshot {
            repo: self.repo_info()?,
            worktrees: self.worktrees(true, true)?,
            agents: self.agents_data(false)?,
            doctor: self.doctor_data()?,
            generated_at: now(),
        })
    }

    /// Save the sessions whose agent process has exited.
    ///
    /// Best effort: a dashboard refresh must never fail because state could not
    /// be written, and the read path already reports a finished runner without
    /// needing the write.
    fn reap_finished_runners(&self) -> Result<()> {
        let Ok(_lock) = self.store.lock_with_timeout(self.lock_timeout) else {
            return Ok(());
        };
        let mut state = self.store.load()?;
        let mut changed = false;
        for session in &mut state.sessions {
            if reap_finished_runner(session) {
                changed = true;
            }
        }
        if changed {
            self.store.save(&state)?;
        }
        Ok(())
    }

    /// CLI entry point for `agentwt snapshot`.
    pub fn snapshot_command(&self, args: SnapshotArgs) -> Result<()> {
        if args.pr {
            self.pr_statuses()?;
        }
        println!("{}", serde_json::to_string_pretty(&self.snapshot()?)?);
        Ok(())
    }

    /// Previews a merge without touching any working tree.
    ///
    /// `git merge-tree --write-tree` performs a real merge into the object
    /// database only. Exit code 0 means the merge would be clean; exit code 1
    /// means conflicts, and the paths follow the tree OID one per line.
    pub fn merge_preview(&self, name: &str, target: Option<&str>) -> Result<MergePreview> {
        let state = self.store.load()?;
        let session = find_session(&state, name)?;
        let branch = session.branch.clone();
        let target = target
            .map(str::to_owned)
            .unwrap_or_else(|| session.base_branch.clone());
        if effective_runner_pid(session).is_some() {
            return Err(Error::Safety(format!(
                "agent for `{name}` is still running; stop it before merging"
            )));
        }
        let (target_path, _) = self.target_worktree(&target)?;
        ensure_clean(&self.git, &target_path)?;
        self.ensure_merge_tree_supported(&target_path)?;

        let output = self.git.raw_output(
            &target_path,
            &[
                "merge-tree",
                "--write-tree",
                "--name-only",
                &target,
                &branch,
            ],
        )?;
        let stdout = String::from_utf8_lossy(&output.stdout).replace("\r\n", "\n");
        let mut lines = stdout.lines();
        let tree = lines
            .next()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .map(str::to_owned);
        let mut conflicts = vec![];
        for line in lines {
            let line = line.trim();
            if line.is_empty() || line.contains(' ') {
                continue;
            }
            conflicts.push(line.to_owned());
        }
        if output.status.success() {
            Ok(MergePreview {
                clean: true,
                conflicts: vec![],
                target,
                branch,
                tree,
                target_path: target_path.display().to_string(),
            })
        } else if let Some(code) = output.status.code() {
            if code == 1 {
                Ok(MergePreview {
                    clean: false,
                    conflicts,
                    target,
                    branch,
                    tree: None,
                    target_path: target_path.display().to_string(),
                })
            } else {
                Err(Error::Git {
                    status: output.status,
                    stderr: String::from_utf8_lossy(&output.stderr).trim().into(),
                })
            }
        } else {
            Err(Error::Git {
                status: output.status,
                stderr: String::from_utf8_lossy(&output.stderr).trim().into(),
            })
        }
    }

    /// CLI entry point for `agentwt merge`.
    pub fn merge(&self, args: MergeArgs) -> Result<()> {
        let state = self.store.load()?;
        let session = find_session(&state, &args.name)?;
        if effective_runner_pid(session).is_some() {
            return Err(Error::Safety(format!(
                "agent for `{}` is still running; stop it before merging",
                args.name
            )));
        }
        let branch = session.branch.clone();
        let target = args
            .into
            .clone()
            .unwrap_or_else(|| session.base_branch.clone());
        let (target_path, _) = self.target_worktree(&target)?;
        ensure_clean(&self.git, &target_path)?;

        if args.preview {
            self.ensure_merge_tree_supported(&target_path)?;
            let preview = self.merge_preview(&args.name, Some(&target))?;
            if preview.clean {
                println!(
                    "merges cleanly: {} -> {} (tree {})",
                    preview.branch,
                    preview.target,
                    preview.tree.unwrap_or_else(|| "unknown".into())
                );
            } else {
                println!("conflicts: {} -> {}", preview.branch, preview.target);
                for file in &preview.conflicts {
                    println!("  {file}");
                }
            }
            return Ok(());
        }

        println!("merge {branch} into {target} in {}", target_path.display());
        self.ensure_no_merge_in_progress(&target_path)?;
        let message = format!("Merge branch '{branch}' into {target}");
        let output = self
            .git
            .raw_output(&target_path, &["merge", "--no-ff", "-m", &message, &branch])?;
        if !output.status.success() {
            // A conflicting merge exits non-zero and writes its report to
            // stdout, so the conflicted paths are the only reliable signal.
            let conflicts = self.conflicted_paths(&target_path);
            if !conflicts.is_empty() {
                return Err(Error::Safety(format!(
                    "merge of `{branch}` into `{target}` has {} conflict(s): {}\n\
the merge is left in progress in {}; resolve it and commit, or run `git merge --abort` there",
                    conflicts.len(),
                    conflicts.join(", "),
                    target_path.display()
                )));
            }
            let stdout = String::from_utf8_lossy(&output.stdout).trim().to_owned();
            let stderr = String::from_utf8_lossy(&output.stderr).trim().to_owned();
            let detail = if stderr.is_empty() { stdout } else { stderr };
            return Err(Error::Git {
                status: output.status,
                stderr: if detail.is_empty() {
                    "git merge failed without output".into()
                } else {
                    detail
                },
            });
        }
        let stdout = String::from_utf8_lossy(&output.stdout);
        if stdout.contains("Already up to date") || stdout.contains("Already up-to-date") {
            println!("{branch} has no new commits for {target}; nothing to merge");
            return Ok(());
        }
        println!("merged {branch} into {target}");
        println!(
            "the merge is local only; run `agentwt push {} --into {target}` to publish",
            args.name
        );
        Ok(())
    }

    /// CLI entry point for `agentwt push`.
    pub fn push(&self, args: PushArgs) -> Result<()> {
        let state = self.store.load()?;
        let session = find_session(&state, &args.name)?;
        if effective_runner_pid(session).is_some() {
            return Err(Error::Safety(format!(
                "agent for `{}` is still running; stop it before pushing",
                args.name
            )));
        }
        let branch = args.into.clone().unwrap_or_else(|| session.branch.clone());
        let remote = args
            .remote
            .clone()
            .unwrap_or_else(|| session.remote.clone());
        let (target_path, _) = self.target_worktree(&branch)?;
        println!("push {branch} to {remote}");
        self.git.run(
            &target_path,
            &[
                "push".into(),
                "--set-upstream".into(),
                remote.clone().into(),
                format!("{branch}:{branch}").into(),
            ],
        )?;
        println!("pushed {branch} to {remote}");
        Ok(())
    }

    /// Reads the trailing lines of a session's supervisor log.
    pub fn logs_view(&self, name: &str, lines: usize) -> Result<LogsView> {
        let state = self.store.load()?;
        let session = find_session(&state, name)?;
        let path = self.store.log_path(&session.id)?;
        let text = fs::read_to_string(&path).unwrap_or_default();
        let all: Vec<&str> = text.lines().collect();
        let take = lines.max(1);
        let truncated = all.len() > take;
        let start = all.len().saturating_sub(take);
        Ok(LogsView {
            lines: all[start..].iter().map(|line| (*line).to_owned()).collect(),
            path: Some(path.display().to_string()),
            truncated,
        })
    }

    /// CLI entry point for `agentwt logs`.
    pub fn logs(&self, args: LogsArgs) -> Result<()> {
        let view = self.logs_view(&args.name, args.lines)?;
        if args.path {
            println!("{}", view.path.unwrap_or_default());
            return Ok(());
        }
        if view.lines.is_empty() {
            println!("no log lines yet for `{}`", args.name);
            return Ok(());
        }
        if view.truncated {
            println!("... showing the last {} lines ...", args.lines);
        }
        for line in &view.lines {
            println!("{line}");
        }
        Ok(())
    }

    /// Computes the session diff against its recorded base branch.
    pub fn diff_data(&self, name: &str) -> Result<DiffResult> {
        let state = self.store.load()?;
        let session = find_session(&state, name)?;
        let path = session.path.to_path()?;
        if !path.is_dir() {
            return Err(Error::Safety(format!(
                "recorded worktree is missing: {}",
                path.display()
            )));
        }
        let base = session.base_branch.clone();
        let base_ref = if self
            .git
            .command(&path, &["rev-parse", "--verify", &base])
            .is_ok()
        {
            base.clone()
        } else {
            format!("origin/{base}")
        };
        let stat = self
            .git
            .text(&path, &["diff", "--stat", &base_ref, "--"])
            .unwrap_or_default();
        let patch = self
            .git
            .text(&path, &["diff", &base_ref, "--"])
            .unwrap_or_default();
        let numstat = self
            .git
            .text(&path, &["diff", "--numstat", &base_ref, "--"])
            .unwrap_or_default();
        let mut files = vec![];
        for line in numstat.lines() {
            let mut parts = line.split('\t');
            let added = parts.next().unwrap_or("0");
            let removed = parts.next().unwrap_or("0");
            let file = parts.next().unwrap_or("");
            if file.is_empty() {
                continue;
            }
            files.push(DiffFile {
                path: file.to_owned(),
                added: added.parse().unwrap_or(0),
                removed: removed.parse().unwrap_or(0),
                untracked: false,
            });
        }

        // `git diff` ignores untracked files, but agents create them
        // constantly. Include them so the diff view matches what is actually
        // in the worktree.
        let untracked = self
            .git
            .text(&path, &["ls-files", "--others", "--exclude-standard", "-z"])
            .unwrap_or_default();
        let mut untracked_patch = String::new();
        for file in untracked.split('\0').filter(|entry| !entry.is_empty()) {
            let full = path.join(file);
            let Ok(bytes) = fs::read(&full) else {
                continue;
            };
            let Ok(content) = String::from_utf8(bytes) else {
                files.push(DiffFile {
                    path: file.to_owned(),
                    added: 0,
                    removed: 0,
                    untracked: true,
                });
                continue;
            };
            let body: Vec<&str> = content.lines().collect();
            let count = body.len() as u32;
            files.push(DiffFile {
                path: file.to_owned(),
                added: count,
                removed: 0,
                untracked: true,
            });
            untracked_patch.push_str(&format!(
                "diff --git a/{file} b/{file}\nnew file mode 100644\n--- /dev/null\n+++ b/{file}\n@@ -0,0 +1,{count} @@\n"
            ));
            for line in &body {
                untracked_patch.push('+');
                untracked_patch.push_str(line);
                untracked_patch.push('\n');
            }
        }
        let mut patch = patch;
        if !untracked_patch.is_empty() {
            if !patch.is_empty() && !patch.ends_with('\n') {
                patch.push('\n');
            }
            patch.push_str(&untracked_patch);
        }
        let mut stat = stat;
        let untracked_count = files.iter().filter(|file| file.untracked).count();
        if untracked_count > 0 {
            if !stat.is_empty() && !stat.ends_with('\n') {
                stat.push('\n');
            }
            stat.push_str(&format!(" {untracked_count} untracked file(s)\n"));
        }
        Ok(DiffResult {
            stat,
            patch,
            base: base_ref,
            files,
        })
    }

    /// CLI entry point for `agentwt diff`.
    pub fn diff_command(&self, args: DiffArgs) -> Result<()> {
        let diff = self.diff_data(&args.name)?;
        if args.name_only {
            for file in &diff.files {
                println!("{}", file.path);
            }
            return Ok(());
        }
        if args.stat {
            if diff.stat.is_empty() {
                println!("no changes against {}", diff.base);
            } else {
                println!("{}", diff.stat);
            }
            return Ok(());
        }
        if diff.patch.is_empty() {
            println!("no changes against {}", diff.base);
        } else {
            println!("{}", diff.patch);
        }
        Ok(())
    }

    /// Creates several sessions from one request, reporting each result.
    pub fn batch_start(&self, requests: Vec<StartArgs>) -> BatchStartResult {
        let mut results = vec![];
        for request in requests {
            let name = request.name.clone();
            match self.start(request) {
                Ok(()) => results.push(BatchStartItem {
                    name,
                    ok: true,
                    stdout: String::new(),
                    stderr: String::new(),
                }),
                Err(error) => results.push(BatchStartItem {
                    name,
                    ok: false,
                    stdout: String::new(),
                    stderr: error.to_string(),
                }),
            }
        }
        BatchStartResult { results }
    }

    /// Finds the worktree that has `branch` checked out.
    fn target_worktree(&self, branch: &str) -> Result<(PathBuf, WorktreeRecord)> {
        if self
            .git
            .command(
                &self.repo.main_root,
                &["rev-parse", "--verify", &format!("refs/heads/{branch}")],
            )
            .is_err()
        {
            return Err(Error::Safety(format!(
                "target branch `{branch}` does not exist"
            )));
        }
        let inventory = self.git.worktrees(&self.repo.main_root)?;
        for record in inventory {
            if record.branch.as_deref() == Some(branch) {
                return Ok((record.path.clone(), record));
            }
        }
        Err(Error::Safety(format!(
            "target branch `{branch}` is not checked out in any worktree; check it out first"
        )))
    }

    fn ensure_merge_tree_supported(&self, cwd: &Path) -> Result<()> {
        let version = self.git.text(cwd, &["version"]).unwrap_or_default();
        let Some(number) = parse_git_version(&version) else {
            return Ok(());
        };
        if number < (2, 38) {
            return Err(Error::Safety(format!(
                "`git merge-tree --write-tree` requires Git 2.38 or newer; found {}",
                version
            )));
        }
        Ok(())
    }

    fn ensure_no_merge_in_progress(&self, path: &Path) -> Result<()> {
        // --git-path resolves correctly inside a linked worktree, where the
        // per-worktree directory differs from the common directory.
        let merge_head = self
            .git
            .text(path, &["rev-parse", "--git-path", "MERGE_HEAD"])?;
        let merge_head = if Path::new(&merge_head).is_absolute() {
            PathBuf::from(merge_head)
        } else {
            path.join(merge_head)
        };
        if merge_head.exists() {
            return Err(Error::Safety(format!(
                "a merge is already in progress in {}; resolve it or run `git merge --abort` there",
                path.display()
            )));
        }
        Ok(())
    }

    /// Paths with unresolved conflicts in `path`, empty when there are none.
    fn conflicted_paths(&self, path: &Path) -> Vec<String> {
        self.git
            .text(path, &["diff", "--name-only", "--diff-filter=U"])
            .unwrap_or_default()
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty())
            .map(str::to_owned)
            .collect()
    }

    /// Refreshes PR/MR status for every managed session and returns it by id.
    pub fn pr_statuses(&self) -> Result<HashMap<String, PrLookup>> {
        let state = self.store.load()?;
        let mut result = HashMap::new();
        for session in &state.sessions {
            result.insert(session.id.clone(), self.pr_lookup(session));
        }
        Ok(result)
    }

    fn pr_lookup(&self, session: &SessionRecord) -> PrLookup {
        if let Some(cached) = self.cached_pr(&session.id) {
            return cached;
        }
        let path = match session.path.to_path() {
            Ok(path) => path,
            Err(error) => {
                return PrLookup {
                    status: None,
                    reason: Some(error.to_string()),
                };
            }
        };
        let lookup = crate::pr::lookup(&self.git, &path, &session.remote, &session.branch);
        if let Ok(mut cache) = self.pr_cache.lock() {
            cache.insert(
                session.id.clone(),
                PrCacheEntry {
                    at: Instant::now(),
                    lookup: lookup.clone(),
                },
            );
        }
        lookup
    }

    fn cached_pr(&self, id: &str) -> Option<PrLookup> {
        let cache = self.pr_cache.lock().ok()?;
        let entry = cache.get(id)?;
        (entry.at.elapsed() < PR_CACHE_TTL).then(|| entry.lookup.clone())
    }

    /// Resolve the ref cleanup and sync should compare against.
    ///
    /// Prefer the recorded remote-tracking branch, but fall back to the local
    /// base branch when the repository has no remote or the remote ref has not
    /// been fetched. Without this fallback, cleanup refuses every session in a
    /// local-only repository because `origin/<base>` does not exist.
    fn resolve_base_ref(&self, cwd: &Path, base: &str, remote: &str) -> String {
        let upstream = format!("{remote}/{base}");
        if self
            .git
            .command(cwd, &["rev-parse", "--verify", &upstream])
            .is_ok()
        {
            upstream
        } else if self
            .git
            .command(cwd, &["rev-parse", "--verify", base])
            .is_ok()
        {
            base.to_owned()
        } else {
            upstream
        }
    }

    fn ahead_behind(
        &self,
        path: &Path,
        base: &str,
        branch: &str,
        remote: &str,
    ) -> Option<(u32, u32)> {
        let base_ref = self.resolve_base_ref(path, base, remote);
        let output = self
            .git
            .text(
                path,
                &[
                    "rev-list",
                    "--left-right",
                    "--count",
                    &format!("{base_ref}...{branch}"),
                ],
            )
            .ok()?;
        let mut parts = output.split_whitespace();
        let behind = parts.next()?.parse().ok()?;
        let ahead = parts.next()?.parse().ok()?;
        Some((ahead, behind))
    }

    pub fn list(&self, args: ListArgs) -> Result<()> {
        if args.pr {
            self.pr_statuses()?;
        }
        // `list` is the CLI's read path, so it settles finished runners the
        // same way a dashboard refresh does. Without this, the state file keeps
        // `running` until something else happens to poll a snapshot.
        self.reap_finished_runners()?;
        let rows = self.worktrees(args.all, args.status)?;
        if args.json {
            println!("{}", serde_json::to_string_pretty(&rows)?);
        } else if rows.is_empty() {
            println!("no sessions yet; run `agentwt start <name>` to create one");
        } else {
            let show_clean = args.status;
            if show_clean {
                println!(
                    "{:<18} {:<9} {:<24} {:<10} {:<8} PATH",
                    "NAME", "KIND", "BRANCH", "STATUS", "CLEAN"
                );
            } else {
                println!(
                    "{:<18} {:<9} {:<24} {:<10} PATH",
                    "NAME", "KIND", "BRANCH", "STATUS"
                );
            }
            for r in rows {
                let clean = match r.clean {
                    Some(true) => "clean",
                    Some(false) => "dirty",
                    None => "-",
                };
                if show_clean {
                    println!(
                        "{:<18} {:<9} {:<24} {:<10} {:<8} {}",
                        r.name,
                        if r.managed { "managed" } else { "external" },
                        r.branch.unwrap_or_else(|| "(detached)".into()),
                        r.agent_status,
                        clean,
                        r.path
                    );
                } else {
                    println!(
                        "{:<18} {:<9} {:<24} {:<10} {}",
                        r.name,
                        if r.managed { "managed" } else { "external" },
                        r.branch.unwrap_or_else(|| "(detached)".into()),
                        r.agent_status,
                        r.path
                    );
                }
            }
        }
        Ok(())
    }

    pub fn open(&self, args: OpenArgs) -> Result<()> {
        let state = self.store.load()?;
        let s = find_session(&state, &args.name)?;
        let path = s.path.to_path()?;
        if !path.is_dir() {
            return Err(Error::Safety(format!(
                "recorded worktree is missing: {}",
                path.display()
            )));
        }
        let terminal = NativeTerminal::from_config(&self.config, s.terminal.as_deref())?;
        let forwarded = if args.agent_args.is_empty() {
            s.agent_args.as_slice()
        } else {
            args.agent_args.as_slice()
        };
        terminal.launch(
            &path,
            &s.slug,
            args.agent.then_some(s.id.as_str()),
            forwarded,
        )
    }

    pub fn sync(&self, args: SyncArgs) -> Result<()> {
        let plan = self.prepare_sync(&args)?;
        if args.dry_run {
            for action in &plan.actions {
                println!("{action}");
            }
            return Ok(());
        }
        let _lock = self.store.lock_with_timeout(self.lock_timeout)?;
        let mut state = self.store.load()?;
        let mut fetched = HashSet::new();
        for item in &plan.sessions {
            let index = session_index(&state, &item.session)
                .ok_or_else(|| Error::SessionNotFound(item.session.clone()))?;
            if clear_stale_runner(&mut state.sessions[index]) {
                self.store.save(&state)?;
            }
            let session = state.sessions[index].clone();
            if effective_runner_pid(&session).is_some() {
                return Err(Error::Safety(format!(
                    "session `{}` has a running agent",
                    session.slug
                )));
            }
            let path = session.path.to_path()?;
            if !path.is_dir() {
                return Err(Error::Safety(format!(
                    "recorded worktree is missing: {}",
                    path.display()
                )));
            }
            ensure_clean(&self.git, &path)?;
            if self
                .git
                .text(&path, &["symbolic-ref", "--quiet", "--short", "HEAD"])
                .is_err()
            {
                return Err(Error::Safety(format!(
                    "session `{}` has detached HEAD",
                    session.slug
                )));
            }
            ensure_no_operation(&self.git, &path)?;
            if fetched.insert(item.remote.clone()) {
                self.git.run(
                    &self.repo.main_root,
                    &["fetch".into(), "--".into(), item.remote.clone().into()],
                )?;
            }
            let upstream = format!("{}/{}", item.remote, item.base);
            self.git
                .run(&path, &["rebase".into(), upstream.clone().into()])
                .map_err(|e| {
                    Error::Message(format!(
                        "rebase stopped in `{}`; resolve conflicts then run `git rebase --continue`, or `git rebase --abort`: {e}",
                        session.slug
                    ))
                })?;
            let index = session_index(&state, &item.session)
                .ok_or_else(|| Error::SessionNotFound(item.session.clone()))?;
            state.sessions[index].base_branch = item.base.clone();
            state.sessions[index].remote = item.remote.clone();
            state.sessions[index].base_commit = self
                .git
                .text(&path, &["rev-parse", &format!("{}^{{commit}}", upstream)])?;
            state.sessions[index].last_sync_at = Some(now());
            state.sessions[index].last_result = "synced".into();
            // Persist after every session so a later conflict cannot discard
            // the work already completed for earlier sessions.
            self.store.save(&state)?;
        }
        Ok(())
    }

    fn prepare_sync(&self, args: &SyncArgs) -> Result<SyncPlan> {
        if !args.all && args.name.is_none() {
            return Err(Error::Message("provide a session name or --all".into()));
        }
        let state = self.store.load()?;
        let indexes = selected_indexes(&state, args.name.as_deref(), args.all)?;
        let mut sessions = vec![];
        let mut actions = vec![];
        for &i in &indexes {
            let s = &state.sessions[i];
            if effective_runner_pid(s).is_some() {
                return Err(Error::Safety(format!(
                    "session `{}` has a running agent",
                    s.slug
                )));
            }
            let path = s.path.to_path()?;
            if !path.is_dir() {
                return Err(Error::Safety(format!(
                    "recorded worktree is missing: {}",
                    path.display()
                )));
            }
            ensure_clean(&self.git, &path)?;
            if self
                .git
                .text(&path, &["symbolic-ref", "--quiet", "--short", "HEAD"])
                .is_err()
            {
                return Err(Error::Safety(format!(
                    "session `{}` has detached HEAD",
                    s.slug
                )));
            }
            ensure_no_operation(&self.git, &path)?;
            let remote = args.remote.clone().unwrap_or_else(|| s.remote.clone());
            let base = args.base.clone().unwrap_or_else(|| s.base_branch.clone());
            actions.push(format!(
                "fetch {remote} and rebase {} onto {remote}/{base}",
                s.slug
            ));
            sessions.push(SyncItem {
                session: s.slug.clone(),
                remote,
                base,
            });
        }
        Ok(SyncPlan { sessions, actions })
    }

    pub fn stop(&self, args: StopArgs) -> Result<()> {
        let _lock = self.store.lock_with_timeout(self.lock_timeout)?;
        let mut state = self.store.load()?;
        let i = session_index(&state, &args.name)
            .ok_or_else(|| Error::SessionNotFound(args.name.clone()))?;
        // A finished agent needs no signal: record that it is gone and stop
        // there. Reporting an error here would leave the caller with a state
        // they cannot fix without reaching for reconcile.
        if reap_finished_runner(&mut state.sessions[i]) {
            self.store.save(&state)?;
            println!(
                "agent for `{}` had already exited; cleared the record",
                args.name
            );
            return Ok(());
        }
        if clear_stale_runner(&mut state.sessions[i]) {
            state.sessions[i].last_result = "stale-runner-cleared".into();
            self.store.save(&state)?;
            println!(
                "cleared stale runner record for `{}`; no process was terminated",
                args.name
            );
            return Ok(());
        }
        let pid = state.sessions[i].runner_pid.ok_or_else(|| {
            Error::Safety(format!(
                "session `{}` has no recorded running agent",
                args.name
            ))
        })?;
        crate::platform::stop_process(
            pid,
            state.sessions[i].process_identity,
            &state.sessions[i].id,
            args.force,
        )?;
        state.sessions[i].last_result = if args.force {
            "force-stop-requested"
        } else {
            "stop-requested"
        }
        .into();
        self.store.save(&state)
    }

    pub fn cleanup(&self, mut args: CleanupArgs) -> Result<()> {
        if !args.yes && !args.dry_run {
            return Err(Error::Message(
                "cleanup requires confirmation; rerun with --yes after reviewing the target".into(),
            ));
        }
        // `--discard` is the "I do not want this session" switch. It turns on
        // every authorization at once so the user does not have to discover
        // three flags through repeated refusals.
        if args.discard {
            args.stop = true;
            args.force_dirty = true;
            args.force_unmerged = true;
        }
        if args.prune_orphans {
            if args.dry_run {
                println!("would run git worktree prune");
            } else {
                self.git
                    .command(&self.repo.main_root, &["worktree", "prune"])?;
            }
            return Ok(());
        }
        let plan = self.prepare_cleanup(&args)?;
        if args.dry_run {
            for slug in &plan.stopped {
                println!("stop agent for {slug} (--stop)");
            }
            for action in &plan.actions {
                println!("{action}");
            }
            return Ok(());
        }
        for slug in &plan.stopped {
            println!("stopped agent for {slug}");
        }
        let _lock = self.store.lock_with_timeout(self.lock_timeout)?;
        let mut state = self.store.load()?;
        for item in &plan.sessions {
            let index = match session_index(&state, &item.session) {
                Some(index) => index,
                None => continue,
            };
            if clear_stale_runner(&mut state.sessions[index]) {
                self.store.save(&state)?;
            }
            let session = state.sessions[index].clone();
            let path = session.path.to_path()?;
            let present = path.is_dir();
            if present {
                if let Err(error) = ensure_no_operation(&self.git, &path) {
                    if args.merged {
                        continue;
                    }
                    return Err(error);
                }
                if !args.force_dirty && ensure_clean(&self.git, &path).is_err() {
                    if args.merged {
                        continue;
                    }
                    return Err(Error::Safety(
                        "worktree is dirty; commit the work, use --force-dirty to remove it anyway, \
or --discard to throw the session away"
                            .into(),
                    ));
                }
            }
            let upstream =
                self.resolve_base_ref(&self.repo.main_root, &session.base_branch, &session.remote);
            let merged = self.git.success(
                &self.repo.main_root,
                &[
                    "merge-base".into(),
                    "--is-ancestor".into(),
                    session.branch.clone().into(),
                    upstream.clone().into(),
                ],
            )?;
            if !merged && !args.force_unmerged && present {
                if args.merged {
                    continue;
                }
                return Err(Error::Safety(format!(
                    "branch `{}` is not merged into its recorded base (`{upstream}`); \
merge it first, use --force-unmerged to delete the unmerged branch, or --discard to throw the session away",
                    session.branch
                )));
            }
            if present {
                println!("remove {} ({})", session.slug, path.display());
            } else {
                println!("forgetting {} (worktree already missing)", session.slug);
            }
            let mut removed_dir = !present;
            if present {
                match self.remove_worktree_dir(&path, args.force_dirty) {
                    Ok(()) => removed_dir = true,
                    Err(error) => {
                        // The directory outlived us. Keep the record and
                        // remember the leftovers so `reconcile` can retry,
                        // whether this was a single target or part of a batch.
                        self.record_leftover(&session, &error.to_string());
                        if args.merged {
                            println!(
                                "skipped {}: worktree could not be deleted; \
close whatever holds it open and run `agentwt reconcile --yes` to retry",
                                session.slug
                            );
                            continue;
                        }
                        // Report the real cause instead of a half-finished
                        // cleanup, and name the recovery path.
                        return Err(error.with_hint(&format!(
                            "session `{}` and its worktree were kept; \
close the holder and run `agentwt reconcile --yes` to retry",
                            session.slug
                        )));
                    }
                }
            }
            if !args.keep_branch && removed_dir {
                let flag = if args.force_unmerged { "-D" } else { "-d" };
                if let Err(error) = self.git.run(
                    &self.repo.main_root,
                    &["branch".into(), flag.into(), session.branch.clone().into()],
                ) {
                    // The worktree is already gone. Keep the branch and drop
                    // the record instead of leaving a record that points at
                    // nothing.
                    println!(
                        "kept branch {} ({}); dropping the session record",
                        session.branch, error
                    );
                }
            }
            if let Some(index) = session_index(&state, &item.session) {
                state.sessions.remove(index);
                self.store.save(&state)?;
            }
        }
        let container = self.container_path()?;
        if container.is_dir() && fs::read_dir(&container)?.next().is_none() {
            fs::remove_dir(container)?;
        }
        Ok(())
    }

    /// Delete a worktree directory.
    ///
    /// `git worktree remove` deletes files one by one and aborts on the first
    /// one it cannot unlink, which on Windows happens constantly: indexers,
    /// antivirus, an editor, or a terminal with the directory as its cwd all
    /// hold handles. A half-deleted worktree is far worse than a retry, so if
    /// Git fails we finish the job ourselves and let `git worktree prune` fix
    /// the metadata in `reconcile`.
    fn remove_worktree_dir(&self, path: &Path, force: bool) -> Result<()> {
        let mut cmd = vec!["worktree".into(), "remove".into()];
        if force {
            cmd.push("--force".into());
        }
        cmd.push(path.as_os_str().to_os_string());
        let mut first_error = None;
        match self.git.run(&self.repo.main_root, &cmd) {
            Ok(_) => {
                // Git can exit 0 having skipped a locked entry, so keep going
                // and finish the tree ourselves.
                if !path.exists() {
                    return Ok(());
                }
            }
            Err(error) => {
                // Keep the original error: it usually names the locked file,
                // which is the most useful thing we can tell the user.
                first_error = Some(error);
            }
        }
        match remove_dir_all_retrying(path) {
            Ok(()) => Ok(()),
            Err(error) => {
                let handles = describe_open_handles(path);
                let cause = first_error
                    .map(|error| format!("{error}"))
                    .unwrap_or_else(|| format!("{error}"));
                Err(Error::Safety(format!(
                    "cannot delete {}: {}{}{}",
                    path.display(),
                    cause.trim_end_matches('.'),
                    if handles.is_empty() { "" } else { "; " },
                    handles
                )))
            }
        }
    }

    /// Worktree directories that could not be deleted, e.g. because another
    /// process held a file open on Windows.
    fn leftover_path(&self) -> PathBuf {
        self.store.dir().join("leftover.json")
    }

    fn load_leftovers(&self) -> HashMap<String, String> {
        let path = self.leftover_path();
        let Ok(bytes) = fs::read(&path) else {
            return HashMap::new();
        };
        serde_json::from_slice::<HashMap<String, String>>(&bytes).unwrap_or_default()
    }

    fn save_leftovers(&self, leftovers: &HashMap<String, String>) -> Result<()> {
        let path = self.leftover_path();
        if leftovers.is_empty() {
            let _ = fs::remove_file(&path);
            return Ok(());
        }
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let bytes = serde_json::to_vec_pretty(leftovers)
            .map_err(|error| Error::Message(format!("cannot encode leftover records: {error}")))?;
        let temp = path.with_extension("json.tmp");
        fs::write(&temp, bytes)?;
        fs::rename(&temp, &path)?;
        Ok(())
    }

    /// Record a worktree directory that survived removal so a later
    /// `reconcile`/`gc` can clean it up without the user re-creating the
    /// session record by hand.
    fn record_leftover(&self, session: &SessionRecord, reason: &str) {
        let mut leftovers = self.load_leftovers();
        leftovers.insert(session.slug.clone(), reason.to_owned());
        if let Err(error) = self.save_leftovers(&leftovers) {
            eprintln!("agentwt: note: could not record leftover directory: {error}");
        }
    }

    /// Delete directories recorded by earlier removals that could not finish.
    ///
    /// Returns the slugs whose directory was actually removed. The caller drops
    /// the matching session records, because a record pointing at a directory
    /// that no longer exists is exactly the inconsistency leftovers must not
    /// leave behind.
    fn sweep_leftovers(&self, dry_run: bool) -> Result<Vec<String>> {
        let leftovers = self.load_leftovers();
        if leftovers.is_empty() {
            return Ok(Vec::new());
        }
        let mut remaining = leftovers.clone();
        let mut deleted = Vec::new();
        for (slug, _) in leftovers {
            let Some(state_slug_path) = self.leftover_dir_for(&slug) else {
                remaining.remove(&slug);
                continue;
            };
            if !state_slug_path.is_dir() {
                // Already gone, by us or by hand: nothing left to retry.
                remaining.remove(&slug);
                deleted.push(slug);
                continue;
            }
            if dry_run {
                println!(
                    "would delete leftover worktree directory {}",
                    state_slug_path.display()
                );
                continue;
            }
            match remove_dir_all_retrying(&state_slug_path) {
                Ok(()) => {
                    remaining.remove(&slug);
                    deleted.push(slug.clone());
                    println!("deleted leftover directory {}", state_slug_path.display());
                }
                Err(error) => {
                    println!(
                        "leftover directory still in use: {} ({error})",
                        state_slug_path.display()
                    );
                }
            }
        }
        if !dry_run {
            self.save_leftovers(&remaining)?;
        }
        Ok(deleted)
    }

    fn leftover_dir_for(&self, slug: &str) -> Option<PathBuf> {
        let container = self.container_path().ok()?;
        Some(container.join(slug))
    }

    fn prepare_cleanup(&self, args: &CleanupArgs) -> Result<CleanupPlan> {
        let state = self.store.load()?;
        let indexes = if args.merged {
            (0..state.sessions.len()).collect()
        } else {
            vec![
                session_index(
                    &state,
                    args.name.as_deref().ok_or_else(|| {
                        Error::Message(
                            "provide a session name, --merged, or --prune-orphans".into(),
                        )
                    })?,
                )
                .ok_or_else(|| Error::SessionNotFound(args.name.clone().unwrap()))?,
            ]
        };
        let mut sessions = vec![];
        let mut actions = vec![];
        let mut stopped: Vec<String> = vec![];
        for i in indexes {
            let s = &state.sessions[i];
            let path = s.path.to_path()?;
            if let Some(pid) = effective_runner_pid(s) {
                if args.merged {
                    continue;
                }
                if args.stop {
                    // Explicitly authorized: stop the recorded agent, then
                    // continue with the removal. A stop that cannot verify the
                    // process identity is still refused, so a reused PID is
                    // never signalled. A dry run reports the intent only.
                    if !args.dry_run {
                        crate::platform::stop_process(pid, s.process_identity, &s.id, true)?;
                    }
                    stopped.push(s.slug.clone());
                } else {
                    return Err(Error::Safety(format!(
                        "agent for `{}` is still running (pid {pid}); \
stop it first with `agentwt stop {}`, or rerun cleanup with --stop",
                        s.slug, s.slug
                    )));
                }
            }
            // A recorded worktree that no longer exists is a stale record, not a
            // safety problem. Removing the record is the only way to recover, so
            // skip the checks that need a live worktree and drop the record.
            let present = path.is_dir();
            if present {
                if let Err(error) = ensure_no_operation(&self.git, &path) {
                    if args.merged {
                        continue;
                    }
                    return Err(error);
                }
                if !args.force_dirty && ensure_clean(&self.git, &path).is_err() {
                    if args.merged {
                        continue;
                    }
                    return Err(Error::Safety(
                        "worktree is dirty; commit the work, use --force-dirty to remove it anyway, \
or --discard to throw the session away"
                            .into(),
                    ));
                }
            }
            let upstream = self.resolve_base_ref(&self.repo.main_root, &s.base_branch, &s.remote);
            let merged = self.git.success(
                &self.repo.main_root,
                &[
                    "merge-base".into(),
                    "--is-ancestor".into(),
                    s.branch.clone().into(),
                    upstream.clone().into(),
                ],
            )?;
            if !merged && !args.force_unmerged && present {
                if args.merged {
                    continue;
                }
                return Err(Error::Safety(format!(
                    "branch `{}` is not merged into its recorded base (`{upstream}`); \
merge it first, use --force-unmerged to delete the unmerged branch, or --discard to throw the session away",
                    s.branch
                )));
            }
            actions.push(if present {
                format!("remove {} ({})", s.slug, path.display())
            } else {
                format!("forget {} (worktree already missing)", s.slug)
            });
            sessions.push(CleanupItem {
                session: s.slug.clone(),
            });
        }
        Ok(CleanupPlan {
            sessions,
            actions,
            stopped,
        })
    }

    pub fn forget(&self, args: ForgetArgs) -> Result<()> {
        let _lock = self.store.lock_with_timeout(self.lock_timeout)?;
        let mut state = self.store.load()?;
        let i = session_index(&state, &args.name)
            .ok_or_else(|| Error::SessionNotFound(args.name.clone()))?;
        if clear_stale_runner(&mut state.sessions[i]) {
            self.store.save(&state)?;
        }
        let s = &state.sessions[i];
        let path = s.path.to_path()?;
        if effective_runner_pid(s).is_some() {
            return Err(Error::Safety(format!(
                "session `{}` has a running agent; stop it first",
                args.name
            )));
        }
        if path.is_dir() {
            // `forget` only drops a record. When the worktree is still on disk
            // the user almost always wants it removed, so name both paths.
            return Err(Error::Safety(format!(
                "worktree still exists at {}; \
use `agentwt cleanup {name} --discard` to remove the worktree and branch, \
or delete the directory yourself and rerun `agentwt forget {name} --yes`",
                path.display(),
                name = args.name
            )));
        }
        if !args.yes {
            println!(
                "would forget {} (branch {} is left untouched)",
                s.slug, s.branch
            );
            return Err(Error::Message(
                "confirmation required; rerun with --yes".into(),
            ));
        }
        println!("forgot {} (branch {} is left untouched)", s.slug, s.branch);
        state.sessions.remove(i);
        self.store.save(&state)
    }

    pub fn doctor(&self, args: DoctorArgs) -> Result<()> {
        let report = self.doctor_data()?;
        println!("ok git repository: {}", report.repository);
        if let Some(terminal) = &report.terminal {
            println!("ok terminal: {terminal}");
        }
        for agent in &report.agents_found {
            println!(
                "ok agent {}: {}",
                agent.name,
                agent
                    .resolved
                    .as_deref()
                    .unwrap_or(agent.executable.as_str())
            );
        }
        if !report.agents_missing.is_empty() {
            println!(
                "optional agents not found: {}",
                report.agents_missing.join(", ")
            );
        }
        if let Some(name) = &report.selected_agent {
            println!("ok selected default agent: {name}");
        }
        for warning in &report.warnings {
            println!("warning: {warning}");
        }
        for issue in &report.issues {
            println!("{issue}");
        }
        if args.repair {
            if !args.yes {
                return Err(Error::Message("doctor repair requires --yes".into()));
            }
            self.git
                .command(&self.repo.main_root, &["worktree", "prune"])?;
            println!("repaired stale Git worktree metadata");
        }
        if !report.issues.is_empty() {
            return Err(Error::Message(format!(
                "doctor found {} issue(s)",
                report.issues.len()
            )));
        }
        Ok(())
    }

    pub fn agents(&self, args: AgentsArgs) -> Result<()> {
        let rows = self.agents_data(args.found)?;
        if args.json {
            println!("{}", serde_json::to_string_pretty(&rows)?);
        } else {
            println!(
                "{:<18} {:<10} {:<8} {:<30} EXECUTABLE",
                "NAME", "STATUS", "PRIORITY", "ALIASES"
            );
            for row in &rows {
                println!(
                    "{:<18} {:<10} {:<8} {:<30} {}",
                    row.name,
                    if row.available { "found" } else { "missing" },
                    row.priority,
                    row.aliases.join(","),
                    row.resolved.as_deref().unwrap_or(row.executable.as_str())
                );
            }
            println!();
            println!("Add any CLI agent in .agentwt.toml:");
            println!("  [agents.my-agent]");
            println!("  executable = \"my-agent\"");
            println!("  args = []");
        }
        Ok(())
    }

    pub fn reconcile(&self, args: ReconcileArgs) -> Result<()> {
        if (args.drop_stale || args.prune) && !args.yes && !args.dry_run {
            return Err(Error::Message(
                "reconcile requires --yes to change state; rerun with --dry-run to preview".into(),
            ));
        }
        let _lock = self.store.lock_with_timeout(self.lock_timeout)?;
        // Retry directory deletions that a locked file blocked earlier. A retry
        // that finally succeeds has to drop the matching record in the same
        // run, otherwise state would point at a directory we just deleted.
        let swept = self.sweep_leftovers(args.dry_run)?;
        let mut state = self.store.load()?;
        let inventory = self.git.worktrees(&self.repo.main_root)?;
        let mut changed = false;
        let mut issues = 0;
        if !swept.is_empty() && !args.dry_run {
            // These records were consistent when the run started: their
            // directory existed, which is why they were recorded as leftovers.
            // This run just deleted that directory, so leaving the record
            // behind would point state at nothing. Dropping it is part of
            // finishing the deletion, not an extra policy decision, so it does
            // not need --drop-stale.
            let dropped: Vec<String> = state
                .sessions
                .iter()
                .filter(|s| swept.contains(&s.slug))
                .map(|s| s.slug.clone())
                .collect();
            for slug in &dropped {
                println!("dropped session {slug} (its leftover directory is now deleted)");
            }
            if !dropped.is_empty() {
                state.sessions.retain(|s| !swept.contains(&s.slug));
                changed = true;
            }
        }
        for i in (0..state.sessions.len()).rev() {
            let session = state.sessions[i].clone();
            let path = session.path.to_path()?;
            let in_inventory = inventory.iter().any(|w| same_path(&w.path, &path));
            let present = path.is_dir();
            let running = effective_runner_pid(&session).is_some();
            if session.runner_pid.is_some() && !running {
                if args.dry_run {
                    // Only a missing process is certain. A live pid with a
                    // different identity needs `--drop-stale` to be judged, so
                    // do not report it as something this run would clear.
                    if reap_finished_runner(&mut state.sessions[i].clone()) {
                        issues += 1;
                        println!("would clear finished runner for {}", session.slug);
                    } else {
                        println!(
                            "session {} has a stale runner record (pid {} in use by another process); \
rerun with --drop-stale --yes to clear it",
                            session.slug,
                            session.runner_pid.unwrap_or_default()
                        );
                    }
                } else {
                    state.sessions[i].last_result = "stale-runner-cleared".into();
                    state.sessions[i].runner_pid = None;
                    state.sessions[i].process_identity = None;
                    changed = true;
                    issues += 1;
                    println!("cleared stale runner for {}", session.slug);
                }
            }
            // The status can also be stuck at `running` with no pid recorded,
            // for example when an older build cleared the pid but not the
            // status. Nothing is holding the session, so fix it here too.
            if !args.dry_run
                && session.runner_pid.is_none()
                && state.sessions[i].last_result == "running"
            {
                state.sessions[i].last_result = "stale-runner-cleared".into();
                changed = true;
                println!("cleared finished agent status for {}", session.slug);
            }
            if !present {
                issues += 1;
                if running {
                    println!(
                        "session {} has a running agent but its worktree is missing; stop it first",
                        session.slug
                    );
                } else if args.drop_stale {
                    if args.dry_run {
                        println!(
                            "would drop stale session {} ({})",
                            session.slug,
                            path.display()
                        );
                    } else {
                        state.sessions.remove(i);
                        changed = true;
                        println!(
                            "dropped stale session {} ({})",
                            session.slug,
                            path.display()
                        );
                    }
                } else {
                    println!(
                        "stale session {} ({}): the worktree is gone; \
run `agentwt gc --yes` to drop the record",
                        session.slug,
                        path.display()
                    );
                }
            } else if !in_inventory {
                // The directory is real but Git no longer knows about it.
                // Dropping the record would orphan the directory, so report it
                // and let the user repair the registration explicitly.
                issues += 1;
                println!(
                    "worktree exists but is not registered with Git: {} (run `git worktree repair`)",
                    path.display()
                );
            }
        }
        let container = self.container_path()?;
        if container.is_dir() {
            let known: HashSet<String> = state.sessions.iter().map(|s| s.slug.clone()).collect();
            for entry in fs::read_dir(&container)? {
                let entry = entry?;
                if entry.file_type()?.is_dir() {
                    let name = entry.file_name().to_string_lossy().into_owned();
                    if !known.contains(&name) {
                        issues += 1;
                        println!(
                            "unmanaged directory in container: {}",
                            entry.path().display()
                        );
                    }
                }
            }
        }
        if args.prune {
            if args.dry_run {
                println!("would run git worktree prune");
            } else {
                self.git
                    .command(&self.repo.main_root, &["worktree", "prune"])?;
                println!("pruned stale Git worktree metadata");
            }
        }
        // `cleanup` removes the container once it empties out. A leftover
        // sweep has just done the same work, so finish the same way instead of
        // leaving an empty directory that the next run reports as unmanaged.
        if !swept.is_empty() && !args.dry_run {
            let container = self.container_path()?;
            if container.is_dir() && fs::read_dir(&container)?.next().is_none() {
                fs::remove_dir(&container)?;
            }
        }
        if changed {
            self.store.save(&state)?;
        }
        if issues == 0 {
            println!("state is consistent");
        }
        Ok(())
    }

    pub fn gc(&self, args: GcArgs) -> Result<()> {
        self.reconcile(ReconcileArgs {
            drop_stale: true,
            prune: true,
            yes: args.yes,
            dry_run: args.dry_run,
        })
    }

    pub fn plan(&self, args: PlanArgs) -> Result<()> {
        let value = match args.action {
            PlanAction::Start(a) => {
                let state = self.store.load()?;
                serde_json::to_value(self.prepare_start(&a, &state)?)?
            }
            PlanAction::Sync(a) => serde_json::to_value(self.prepare_sync(&a)?)?,
            PlanAction::Cleanup(a) => {
                if a.prune_orphans {
                    serde_json::json!({ "actions": ["run git worktree prune"] })
                } else {
                    serde_json::to_value(self.prepare_cleanup(&a)?)?
                }
            }
        };
        println!("{}", serde_json::to_string_pretty(&value)?);
        Ok(())
    }

    pub fn run_agent(&self, args: RunArgs) -> Result<()> {
        let lock = self.store.lock_with_timeout(self.lock_timeout)?;
        let mut state = self.store.load()?;
        drop(lock);
        let code = crate::session::run(
            &self.store,
            &self.config,
            &mut state,
            &args.session_id,
            &args.agent_args,
        )?;
        if code == 0 {
            Ok(())
        } else {
            Err(Error::AgentExit(code))
        }
    }

    fn resolve_agent(&self, requested: Option<&str>) -> Result<String> {
        let selection = requested.unwrap_or(&self.config.default_agent);
        if selection != "auto" {
            let spec = self.config.agent(selection)?;
            if resolve_agent_executable(&spec).is_none() {
                return Err(Error::MissingExecutable(spec.executable));
            }
            return Ok(spec.name);
        }

        let mut candidates: Vec<_> = self.config.agents.iter().collect();
        candidates.sort_by_key(|(_, agent)| agent.priority);
        for (name, _) in candidates {
            let spec = self.config.agent(name)?;
            if resolve_agent_executable(&spec).is_some() {
                return Ok(spec.name);
            }
        }
        Err(Error::Message(
            "automatic agent detection found no configured agent on PATH; install one, add an adapter in .agentwt.toml, or use --agent".into(),
        ))
    }

    fn container_path(&self) -> Result<PathBuf> {
        let pattern = self
            .config
            .worktree_pattern()
            .replace("${repo_name}", &self.repo.name);
        let logical = Path::new(&pattern);
        if logical.is_absolute()
            || logical
                .components()
                .any(|c| matches!(c, Component::Prefix(_) | Component::RootDir))
        {
            return Err(Error::Config(
                "worktree_root must be a relative logical path".into(),
            ));
        }
        let parents = logical
            .components()
            .filter(|c| matches!(c, Component::ParentDir))
            .count();
        if parents > 1 || logical.components().any(|c| matches!(c, Component::CurDir)) {
            return Err(Error::Config(
                "worktree_root may contain at most one leading `..`".into(),
            ));
        }
        let path = self.repo.main_root.join(logical);
        let parent = path
            .parent()
            .ok_or_else(|| Error::Config("invalid worktree_root".into()))?
            .to_owned();
        let parent = crate::platform::canonicalize(&parent)?;
        let name = path
            .file_name()
            .ok_or_else(|| Error::Config("invalid worktree_root".into()))?;
        let result = parent.join(name);
        if is_within(&result, &self.repo.main_root) {
            return Err(Error::Safety(
                "worktree container must be outside the main repository".into(),
            ));
        }
        Ok(result)
    }
}

fn is_not_a_repository(stderr: &str) -> bool {
    let lower = stderr.to_ascii_lowercase();
    lower.contains("not a git repository")
        || lower.contains("not a repository")
        || lower.contains("must be run in a work tree")
}

fn validate_name(name: &str) -> Result<()> {
    if name.is_empty()
        || name == "."
        || name == ".."
        || name
            .chars()
            .any(|c| matches!(c, '/' | '\\') || c.is_control())
        || name.ends_with('.')
        || name.ends_with(' ')
    {
        return Err(Error::InvalidName(
            name.into(),
            "use a simple path-safe slug".into(),
        ));
    }
    if name.contains("..")
        || name
            .chars()
            .any(|c| matches!(c, '~' | '^' | ':' | '?' | '*' | '['))
        || name.ends_with(".lock")
        || name.starts_with('-')
    {
        return Err(Error::InvalidName(
            name.into(),
            "contains characters forbidden in Git refs".into(),
        ));
    }
    if cfg!(windows) {
        let stem = name.split('.').next().unwrap_or(name).to_ascii_uppercase();
        let bytes = stem.as_bytes();
        if ["CON", "PRN", "AUX", "NUL"].contains(&stem.as_str())
            || (bytes.len() == 4
                && (bytes[..3] == *b"COM" || bytes[..3] == *b"LPT")
                && bytes[3].is_ascii_digit()
                && bytes[3] != b'0')
        {
            return Err(Error::InvalidName(
                name.into(),
                "reserved Windows device name".into(),
            ));
        }
    }
    Ok(())
}
fn ensure_clean(git: &Git, path: &Path) -> Result<()> {
    ensure_clean_with(git, path, false)
}

/// Checks that a worktree has no tracked or untracked changes.
///
/// Ignored files are excluded by default: build output and dependency
/// directories such as `target/` or `node_modules/` are present in almost
/// every real checkout and are not a reason to refuse an operation.
///
/// agentwt's own configuration file is also excluded. `init` writes it as an
/// untracked file, so counting it would make the documented `init` then
/// `start` sequence fail on its own output.
fn ensure_clean_with(git: &Git, path: &Path, include_ignored: bool) -> Result<()> {
    let mut args = vec!["status", "--porcelain=v1", "-z"];
    if include_ignored {
        args.push("--ignored=matching");
    }
    let output = git.command(path, &args)?;
    let dirty = output
        .split(|b| *b == 0)
        .filter(|entry| !entry.is_empty())
        .any(|entry| !is_agentwt_config_entry(entry));
    if dirty {
        Err(Error::Safety(format!(
            "worktree is dirty: {}",
            path.display()
        )))
    } else {
        Ok(())
    }
}

/// Returns true for a porcelain entry describing agentwt's own config file.
///
/// Porcelain v1 entries are `XY <path>`; the path is the remainder after the
/// first three bytes. Only untracked or ignored entries qualify, so a tracked
/// `.agentwt.toml` that the user modified still counts as dirty.
fn is_agentwt_config_entry(entry: &[u8]) -> bool {
    if entry.len() < 4 {
        return false;
    }
    let status = &entry[..2];
    if status != b"??" && status != b"!!" {
        return false;
    }
    entry[3..] == *b".agentwt.toml"
}
fn ensure_no_operation(git: &Git, path: &Path) -> Result<()> {
    let git_dir = PathBuf::from(git.text(path, &["rev-parse", "--absolute-git-dir"])?);
    for name in [
        "rebase-merge",
        "rebase-apply",
        "MERGE_HEAD",
        "CHERRY_PICK_HEAD",
        "BISECT_LOG",
    ] {
        if git_dir.join(name).exists() {
            return Err(Error::Safety(format!(
                "Git operation is in progress in {}",
                path.display()
            )));
        }
    }
    Ok(())
}
fn session_index(state: &RepositoryState, name: &str) -> Option<usize> {
    state.sessions.iter().position(|s| {
        if cfg!(windows) {
            s.slug.eq_ignore_ascii_case(name)
        } else {
            s.slug == name
        }
    })
}
fn find_session<'a>(state: &'a RepositoryState, name: &str) -> Result<&'a SessionRecord> {
    session_index(state, name)
        .map(|i| &state.sessions[i])
        .ok_or_else(|| Error::SessionNotFound(name.into()))
}
fn selected_indexes(state: &RepositoryState, name: Option<&str>, all: bool) -> Result<Vec<usize>> {
    if all {
        Ok((0..state.sessions.len()).collect())
    } else {
        let n = name.ok_or_else(|| Error::Message("provide a session name or --all".into()))?;
        Ok(vec![
            session_index(state, n).ok_or_else(|| Error::SessionNotFound(n.into()))?,
        ])
    }
}
fn make_id(common: &Path, slug: &str) -> String {
    let input = format!(
        "{}\0{}\0{}\0{}",
        common.display(),
        slug,
        now(),
        std::process::id()
    );
    blake3::hash(input.as_bytes()).to_hex()[..24].to_string()
}
fn path_key(path: &Path) -> String {
    let s = path.to_string_lossy().replace('\\', "/");
    if cfg!(windows) { s.to_lowercase() } else { s }
}
fn same_path(a: &Path, b: &Path) -> bool {
    path_key(&crate::platform::canonicalize(a).unwrap_or_else(|_| a.to_owned()))
        == path_key(&crate::platform::canonicalize(b).unwrap_or_else(|_| b.to_owned()))
}
fn is_within(path: &Path, root: &Path) -> bool {
    let p = path_key(path);
    let r = path_key(root);
    p == r || p.strip_prefix(&r).is_some_and(|x| x.starts_with('/'))
}
fn ensure_target_safe(target: &Path, worktrees: &[WorktreeRecord]) -> Result<()> {
    if worktrees
        .iter()
        .any(|w| same_path(&w.path, target) || is_within(target, &w.path))
    {
        return Err(Error::Safety(
            "destination is inside a registered worktree".into(),
        ));
    }
    let mut cursor = target.parent();
    while let Some(p) = cursor {
        if p.exists() && fs::symlink_metadata(p)?.file_type().is_symlink() {
            return Err(Error::Safety(format!(
                "unexpected symlink/junction traversal at {}",
                p.display()
            )));
        }
        cursor = p.parent();
    }
    Ok(())
}

/// Parses `git version 2.49.0.windows.1` into `(2, 49)`.
fn parse_git_version(text: &str) -> Option<(u32, u32)> {
    let digits = text
        .split_whitespace()
        .find(|part| part.chars().next().is_some_and(|c| c.is_ascii_digit()))?;
    let mut parts = digits.split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next()?.parse().ok()?;
    Some((major, minor))
}

/// Unix seconds of the newest commit reachable from the worktree HEAD.
fn last_commit_at(git: &Git, path: &Path) -> Option<u64> {
    git.text(path, &["show", "-s", "--format=%ct", "HEAD"])
        .ok()?
        .trim()
        .parse()
        .ok()
}

/// Combines `--prompt` with any arguments forwarded after `--`.
///
/// The prompt is placed first so that agent adapters that expect a single
/// positional task argument receive it before any flags.
fn effective_agent_args(args: &StartArgs) -> Vec<String> {
    let mut result = vec![];
    if let Some(prompt) = &args.prompt {
        let trimmed = prompt.trim();
        if !trimmed.is_empty() {
            result.push(trimmed.to_owned());
        }
    }
    result.extend(args.agent_args.iter().cloned());
    result
}

impl Service {
    /// Create the first commit when the repository has none.
    ///
    /// `start` needs a commit to branch from. On a freshly initialized
    /// repository the only alternative is to make the user run two Git
    /// commands first, so do it here. This is the only automatic commit
    /// agentwt performs, and it only runs when HEAD does not resolve to a
    /// commit. `git add -A` respects `.gitignore`; an empty repository gets an
    /// empty commit so HEAD exists.
    fn ensure_initial_commit(&self) -> Result<()> {
        if self.has_commits()? {
            return Ok(());
        }
        self.git
            .run(&self.repo.main_root, &["add".into(), "-A".into()])?;
        let staged = !self.git.success(
            &self.repo.main_root,
            &["diff".into(), "--cached".into(), "--quiet".into()],
        )?;
        let mut commit: Vec<OsString> = vec!["commit".into(), "-m".into(), "initial commit".into()];
        if !staged {
            commit.push("--allow-empty".into());
        }
        self.git
            .run(&self.repo.main_root, &commit)
            .map_err(|error| {
                Error::Safety(format!(
                    "repository has no commits and the initial commit could not be created: \
{error}; configure git user.name and user.email, or run \
`git add -A && git commit -m \"initial commit\"` yourself"
                ))
            })?;
        println!("created initial commit (repository had no commits)");
        Ok(())
    }

    /// True when HEAD resolves to a commit. A freshly `git init`-ed repository
    /// has no commits, so nothing can branch from it yet.
    fn has_commits(&self) -> Result<bool> {
        Ok(self
            .git
            .command(
                &self.repo.main_root,
                &["rev-parse", "--verify", "HEAD^{commit}"],
            )
            .is_ok())
    }
}

fn effective_runner_pid(session: &SessionRecord) -> Option<u32> {
    let pid = session.runner_pid?;
    match session.process_identity {
        Some(expected) if crate::platform::process_identity(pid) != Some(expected) => None,
        _ => Some(pid),
    }
}

/// Forget a runner whose process has finished.
///
/// Closing the terminal kills the supervisor, so the process that recorded
/// itself as the runner is gone and `last_result` stays `running` forever.
/// Clearing the identifier is not enough on its own: the status a UI shows has
/// to move off `running` too, otherwise the session still looks like it has an
/// agent attached after the window has closed.
///
/// A process that is still alive but whose identity differs is *not* touched:
/// that pid may have been reused by an unrelated program, and judging it is a
/// separate decision that stays with `stop` and `reconcile`.
///
/// Returns true when the session changed and needs saving.
fn reap_finished_runner(session: &mut SessionRecord) -> bool {
    // A live pid with a different identity is left alone on purpose: the number
    // may have been reused by an unrelated program, and deciding that is what
    // `stop` and `reconcile` are for.
    let (Some(pid), Some(_identity)) = (session.runner_pid, session.process_identity) else {
        return false;
    };
    if crate::platform::process_identity(pid).is_some() {
        // Only `None` proves the process finished; anything else means the
        // supervisor is alive or its pid was reused.
        return false;
    }
    session.runner_pid = None;
    session.process_identity = None;
    session.last_result = RUNNER_GONE.into();
    true
}

/// `last_result` value for an agent that finished without recording its own
/// exit code, i.e. because its supervisor was terminated with the terminal.
const RUNNER_GONE: &str = "exited";

fn clear_stale_runner(session: &mut SessionRecord) -> bool {
    let (Some(pid), Some(expected_identity)) = (session.runner_pid, session.process_identity)
    else {
        return false;
    };
    if crate::platform::process_identity(pid) == Some(expected_identity) {
        return false;
    }
    session.runner_pid = None;
    session.process_identity = None;
    true
}

/// Delete a directory tree, retrying briefly.
///
/// Windows unlink failures are frequently transient (a scanner or indexer
/// letting go), so a few spaced attempts rescue most of them. On Unix the
/// first attempt either works or the permissions are genuinely wrong.
fn remove_dir_all_retrying(path: &Path) -> std::io::Result<()> {
    // Windows releases handles asynchronously: a terminal that just closed, a
    // scanner finishing a read, or an editor saving can each hold a file for a
    // moment. Retrying for a few seconds rescues most of those instead of
    // making the user rerun the command.
    let delays = [0u64, 100, 250, 500, 1000, 1500];
    let mut last = None;
    for (index, delay) in delays.iter().enumerate() {
        if *delay > 0 {
            std::thread::sleep(Duration::from_millis(*delay));
        }
        if index == 4 {
            // Read-only files (common in .git) fail with Permission denied
            // rather than a lock error; clear the bit before the last tries.
            clear_readonly_tree(path);
        }
        match fs::remove_dir_all(path) {
            Ok(()) => return Ok(()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            Err(error) => {
                last = Some(error);
                if index + 1 == delays.len() {
                    break;
                }
            }
        }
    }
    // A partial delete can leave an empty husk behind; that still counts as
    // gone for our purposes, so treat "nothing left in it" as success.
    if !path.exists() {
        return Ok(());
    }
    Err(last.unwrap_or_else(|| std::io::Error::other("directory could not be removed")))
}

/// Clear the read-only bit on every entry under `path`, ignoring failures.
///
/// `remove_dir_all` reports a read-only file as a permission error, which is
/// indistinguishable from a lock to the caller but has a trivial fix.
fn clear_readonly_tree(path: &Path) {
    let Ok(entries) = fs::read_dir(path) else {
        return;
    };
    for entry in entries.flatten() {
        let child = entry.path();
        let Ok(metadata) = fs::symlink_metadata(&child) else {
            continue;
        };
        if metadata.is_dir() {
            clear_readonly_tree(&child);
        }
        if metadata.permissions().readonly() {
            let mut permissions = metadata.permissions();
            #[allow(clippy::permissions_set_readonly_false)]
            permissions.set_readonly(false);
            let _ = fs::set_permissions(&child, permissions);
        }
    }
}

/// Best-effort hint about what is holding the directory open.
fn describe_open_handles(path: &Path) -> String {
    let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
        return String::new();
    };
    let hint = format!(
        "another process is holding a file in `{name}` open. Close any editor, terminal, \
file explorer, or running agent whose working directory is inside it, then retry"
    );
    #[cfg(windows)]
    let hint = {
        let mut hint = hint;
        // Only mention the tool actually present on this machine.
        if which_on_path("handle.exe") {
            hint.push_str(&format!("; find the holder with `handle.exe \"{name}\"`"));
        }
        hint
    };
    hint
}

#[cfg(windows)]
fn which_on_path(program: &str) -> bool {
    std::env::var_os("PATH")
        .map(|path| {
            std::env::split_paths(&path).any(|dir| {
                let candidate = dir.join(program);
                candidate.is_file()
            })
        })
        .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn names() {
        for good in ["auth-refactor", "issue_42", "ünicode"] {
            assert!(validate_name(good).is_ok());
        }
        for bad in ["", "../x", "a/b", "bad.lock", "a..b", "x "] {
            assert!(validate_name(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn retrying_removal_accepts_an_already_missing_directory() {
        let dir = std::env::temp_dir().join(format!("agentwt-missing-{}", std::process::id()));
        assert!(remove_dir_all_retrying(&dir).is_ok());
    }

    #[test]
    fn retrying_removal_deletes_a_normal_tree() {
        let dir = std::env::temp_dir().join(format!("agentwt-tree-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("a/b")).unwrap();
        fs::write(dir.join("a/b/file.txt"), "x").unwrap();
        assert!(remove_dir_all_retrying(&dir).is_ok());
        assert!(!dir.exists());
    }

    #[test]
    fn retrying_removal_clears_read_only_entries() {
        let dir = std::env::temp_dir().join(format!("agentwt-ro-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("nested")).unwrap();
        fs::write(dir.join("nested/ro.txt"), "x").unwrap();
        let mut permissions = fs::metadata(dir.join("nested/ro.txt"))
            .unwrap()
            .permissions();
        permissions.set_readonly(true);
        fs::set_permissions(dir.join("nested/ro.txt"), permissions).unwrap();
        // The read-only bit must not turn a removable tree into a failure.
        assert!(remove_dir_all_retrying(&dir).is_ok());
        assert!(!dir.exists());
    }

    #[test]
    fn open_handle_hint_names_a_holder_and_a_next_step() {
        let hint = describe_open_handles(Path::new("/tmp/agentwt/hero-section"));
        assert!(hint.contains("hero-section"), "{hint}");
        assert!(hint.contains("holding a file"), "{hint}");
        assert!(hint.contains("retry"), "{hint}");
    }

    #[test]
    fn hints_do_not_repeat_the_safety_prefix() {
        let error = Error::Safety("cannot delete /x".into()).with_hint("run reconcile");
        let rendered = error.to_string();
        assert_eq!(
            rendered.matches("safety check failed").count(),
            1,
            "{rendered}"
        );
        assert!(rendered.contains("cannot delete /x"), "{rendered}");
        assert!(rendered.contains("run reconcile"), "{rendered}");
        // Non-safety errors still get the hint appended.
        let plain = Error::Message("boom".into())
            .with_hint("try again")
            .to_string();
        assert_eq!(plain, "boom (try again)");
    }

    #[test]
    fn name_validation_never_panics_on_arbitrary_input() {
        let mut state = 0x0123_4567_89ab_cdefu64;
        for _ in 0..2_000 {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            let len = (state % 32) as usize;
            let mut bytes = Vec::with_capacity(len);
            for _ in 0..len {
                state ^= state << 13;
                state ^= state >> 7;
                state ^= state << 17;
                bytes.push((state & 0xff) as u8);
            }
            let name = String::from_utf8_lossy(&bytes);
            let _ = validate_name(&name);
        }
    }

    #[test]
    fn only_genuine_not_a_repository_errors_are_mapped() {
        assert!(is_not_a_repository(
            "fatal: not a git repository (or any of the parent directories): .git"
        ));
        assert!(is_not_a_repository(
            "fatal: this operation must be run in a work tree"
        ));
        assert!(!is_not_a_repository(
            "fatal: detected dubious ownership in repository at '/x'"
        ));
        assert!(!is_not_a_repository("fatal: Needed a single revision"));
    }

    #[test]
    fn agentwt_config_is_not_treated_as_dirty() {
        assert!(is_agentwt_config_entry(b"?? .agentwt.toml"));
        assert!(is_agentwt_config_entry(b"!! .agentwt.toml"));
        // A tracked config the user edited is a real change.
        assert!(!is_agentwt_config_entry(b" M .agentwt.toml"));
        // Other untracked files still count.
        assert!(!is_agentwt_config_entry(b"?? notes.txt"));
        assert!(!is_agentwt_config_entry(b"?? src/.agentwt.toml"));
    }

    #[test]
    fn stale_runner_record_is_cleared_without_touching_the_reused_pid() {
        let pid = std::process::id();
        let current_identity = crate::platform::process_identity(pid).unwrap();
        let mut session = SessionRecord {
            id: "id".into(),
            slug: "test".into(),
            path: NativePath::new(Path::new(".")),
            branch: "agent/test".into(),
            base_branch: "main".into(),
            remote: "origin".into(),
            base_commit: "commit".into(),
            platform: std::env::consts::OS.into(),
            agent: "codex".into(),
            agent_args: vec![],
            prompt: None,
            terminal: None,
            created_at: 0,
            last_sync_at: None,
            runner_pid: Some(pid),
            process_identity: Some(current_identity.wrapping_add(1)),
            migrated_paths: vec![],
            last_result: "running".into(),
        };

        assert!(clear_stale_runner(&mut session));
        assert_eq!(session.runner_pid, None);
        assert_eq!(session.process_identity, None);
    }

    fn session_with_runner(pid: u32, identity: u64, last_result: &str) -> SessionRecord {
        SessionRecord {
            id: "id".into(),
            slug: "test".into(),
            path: NativePath::new(Path::new(".")),
            branch: "agent/test".into(),
            base_branch: "main".into(),
            remote: "origin".into(),
            base_commit: "commit".into(),
            platform: std::env::consts::OS.into(),
            agent: "codex".into(),
            agent_args: vec![],
            prompt: None,
            terminal: None,
            created_at: 0,
            last_sync_at: None,
            runner_pid: Some(pid),
            process_identity: Some(identity),
            migrated_paths: vec![],
            last_result: last_result.into(),
        }
    }

    /// A pid that is not running, so `process_identity` reports `None`.
    fn dead_pid() -> u32 {
        // Upper range pids are not allocated in practice on any supported
        // platform, and `process_identity` returns `None` for one that is gone.
        u32::MAX - 1
    }

    #[test]
    fn a_finished_runner_is_reaped_and_the_status_leaves_running() {
        let mut session = session_with_runner(dead_pid(), 1234, "running");
        assert!(reap_finished_runner(&mut session));
        assert_eq!(session.runner_pid, None);
        assert_eq!(session.process_identity, None);
        // The status must not stay `running`: that is what made the session
        // look occupied after its terminal was closed.
        assert_eq!(session.last_result, RUNNER_GONE);
    }

    #[test]
    fn reaping_leaves_a_live_runner_alone() {
        let pid = std::process::id();
        let identity = crate::platform::process_identity(pid).unwrap();
        let mut session = session_with_runner(pid, identity, "running");
        assert!(!reap_finished_runner(&mut session));
        assert_eq!(session.runner_pid, Some(pid));
        assert_eq!(session.last_result, "running");
    }

    #[test]
    fn reaping_never_judges_a_reused_pid() {
        // The process is alive but its identity differs, so this is somebody
        // else's program. Clearing it here would contradict the rule that a
        // reused pid is never acted on.
        let pid = std::process::id();
        let identity = crate::platform::process_identity(pid)
            .unwrap()
            .wrapping_add(1);
        let mut session = session_with_runner(pid, identity, "running");
        assert!(!reap_finished_runner(&mut session));
        assert_eq!(session.runner_pid, Some(pid));
    }

    #[test]
    fn reaping_needs_a_recorded_identity() {
        let mut session = session_with_runner(dead_pid(), 0, "running");
        session.process_identity = None;
        assert!(!reap_finished_runner(&mut session));
        assert_eq!(session.runner_pid, Some(dead_pid()));
    }
}
