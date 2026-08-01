use std::{
    collections::HashSet,
    ffi::OsString,
    fs,
    path::{Component, Path, PathBuf},
};

use serde::Serialize;

use crate::{
    Error, Result,
    cli::{
        CleanupArgs, DoctorArgs, InitArgs, ListArgs, OpenArgs, RunArgs, StartArgs, StopArgs,
        SyncArgs,
    },
    config::{self, Config},
    git::{Git, GitBackend, WorktreeRecord},
    migration::{ConfigMigrator, LocalConfigMigrator},
    state::{NativePath, RepositoryState, RepositoryStore, SessionRecord, StateStore, now},
    terminal::{NativeTerminal, TerminalLauncher, executable_exists},
};

pub struct Service {
    git: Git,
    repo: Repository,
    config: Config,
    store: RepositoryStore,
}
struct Repository {
    main_root: PathBuf,
    common_dir: PathBuf,
    name: String,
}

#[derive(Serialize)]
struct ListRow {
    name: String,
    managed: bool,
    platform: String,
    branch: Option<String>,
    base: Option<String>,
    path: String,
    clean: Option<bool>,
    agent_status: String,
}

impl Service {
    pub fn discover(git_executable: Option<PathBuf>) -> Result<Self> {
        let git = Git::new(git_executable);
        let cwd = std::env::current_dir()?;
        let inside = git
            .text(&cwd, &["rev-parse", "--is-inside-work-tree"])
            .map_err(|e| match e {
                Error::Git { .. } => Error::NotRepository,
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
        })
    }

    pub fn init(&self, args: InitArgs) -> Result<()> {
        let terminal = NativeTerminal::from_config(&self.config, None)?;
        println!("repository: {}", self.repo.main_root.display());
        println!("git common directory: {}", self.repo.common_dir.display());
        println!("platform: {}", std::env::consts::OS);
        println!("terminal: {}", terminal.executable().unwrap_or("none"));
        for (name, agent) in &self.config.agents {
            println!(
                "agent {name}: {} ({})",
                agent.executable,
                if executable_exists(&agent.executable) {
                    "found"
                } else {
                    "missing"
                }
            );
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
        println!("would write: {}", path.display());
        if args.dry_run {
            return Ok(());
        }
        if !args.yes {
            return Err(Error::Message(
                "confirmation required; inspect the preview and rerun with --yes".into(),
            ));
        }
        crate::platform::ensure_parent(&path)?;
        fs::write(
            &path,
            "branch_prefix = \"agent/\"\ndefault_agent = \"auto\"\ndefault_remote = \"origin\"\n\n[terminal]\nkind = \"auto\"\n\n[agents.claude]\nexecutable = \"claude\"\nargs = []\n\n[agents.codex]\nexecutable = \"codex\"\nargs = []\n",
        )?;
        Ok(())
    }

    pub fn start(&self, args: StartArgs) -> Result<()> {
        validate_name(&args.name)?;
        let lock = self.store.lock()?;
        let mut state = self.store.load()?;
        if session_index(&state, &args.name).is_some() {
            return Err(Error::SessionExists(args.name));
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
                args.name,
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
        let base_branch = match args.base {
            Some(b) => b,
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
            .unwrap_or_else(|| self.config.default_remote.clone());
        let agent = self.resolve_agent(args.agent.as_deref())?;
        let terminal = NativeTerminal::from_config(&self.config, args.terminal.as_deref())?;
        println!(
            "create {} on {} at {}",
            branch,
            base_commit,
            target.display()
        );
        if args.dry_run {
            return Ok(());
        }
        fs::create_dir_all(&container)?;
        let add = vec![
            OsString::from("worktree"),
            "add".into(),
            "-b".into(),
            branch.clone().into(),
            target.as_os_str().into(),
            base_commit.clone().into(),
        ];
        if let Err(error) = self.git.run(&self.repo.main_root, &add) {
            self.rollback_start(&target, &branch);
            return Err(error);
        }
        let migrated =
            match (LocalConfigMigrator { git: &self.git }).migrate(&self.repo.main_root, &target) {
                Ok(v) => v,
                Err(e) => {
                    self.rollback_start(&target, &branch);
                    return Err(e);
                }
            };
        let id = make_id(&self.repo.common_dir, &args.name);
        let record = SessionRecord {
            id: id.clone(),
            slug: args.name.clone(),
            path: NativePath::new(&crate::platform::canonicalize(&target)?),
            branch: branch.clone(),
            base_branch,
            remote,
            base_commit,
            platform: std::env::consts::OS.into(),
            agent,
            created_at: now(),
            last_sync_at: None,
            runner_pid: None,
            process_identity: None,
            migrated_paths: migrated.iter().map(|p| NativePath::new(p)).collect(),
            last_result: "created".into(),
        };
        state.sessions.push(record);
        if let Err(e) = self.store.save(&state) {
            for p in migrated.iter().rev() {
                let _ = fs::remove_file(p);
            }
            self.rollback_start(&target, &branch);
            return Err(e);
        }
        drop(lock);
        if !args.no_launch {
            if let Err(e) = terminal.launch(&target, &args.name, Some(&id), &args.agent_args) {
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

    fn rollback_start(&self, target: &Path, branch: &str) {
        let _ = self.git.run(
            &self.repo.main_root,
            &[
                "worktree".into(),
                "remove".into(),
                "--force".into(),
                target.as_os_str().into(),
            ],
        );
        let _ = self.git.run(
            &self.repo.main_root,
            &["branch".into(), "-D".into(), branch.into()],
        );
    }

    pub fn list(&self, args: ListArgs) -> Result<()> {
        let state = self.store.load()?;
        let inventory = self.git.worktrees(&self.repo.main_root)?;
        let mut rows = vec![];
        let mut known = HashSet::new();
        for s in &state.sessions {
            let path = s.path.to_path()?;
            known.insert(path_key(&path));
            let git_w = inventory.iter().find(|w| same_path(&w.path, &path));
            let clean = args.status.then(|| ensure_clean(&self.git, &path).is_ok());
            rows.push(ListRow {
                name: s.slug.clone(),
                managed: true,
                platform: s.platform.clone(),
                branch: git_w
                    .and_then(|w| w.branch.clone())
                    .or_else(|| Some(s.branch.clone())),
                base: Some(s.base_branch.clone()),
                path: path.display().to_string(),
                clean,
                agent_status: if s.runner_pid.is_some() {
                    "running".into()
                } else {
                    s.last_result.clone()
                },
            });
        }
        if args.all {
            for w in inventory {
                if !known.contains(&path_key(&w.path)) {
                    rows.push(ListRow {
                        name: "external".into(),
                        managed: false,
                        platform: std::env::consts::OS.into(),
                        branch: w.branch,
                        base: None,
                        path: w.path.display().to_string(),
                        clean: args
                            .status
                            .then(|| ensure_clean(&self.git, &w.path).is_ok()),
                        agent_status: "external".into(),
                    });
                }
            }
        }
        if args.json {
            println!("{}", serde_json::to_string_pretty(&rows)?);
        } else {
            for r in rows {
                println!(
                    "{:<18} {:<9} {:<24} {}",
                    r.name,
                    if r.managed { "managed" } else { "external" },
                    r.branch.unwrap_or_else(|| "(detached)".into()),
                    r.path
                );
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
        NativeTerminal::from_config(&self.config, None)?.launch(
            &path,
            &s.slug,
            args.agent.then_some(s.id.as_str()),
            &args.agent_args,
        )
    }

    pub fn sync(&self, args: SyncArgs) -> Result<()> {
        if !args.all && args.name.is_none() {
            return Err(Error::Message("provide a session name or --all".into()));
        }
        let _lock = self.store.lock()?;
        let mut state = self.store.load()?;
        let indexes = selected_indexes(&state, args.name.as_deref(), args.all)?;
        let mut fetched = HashSet::new();
        for &i in &indexes {
            let s = &state.sessions[i];
            if s.runner_pid.is_some() {
                return Err(Error::Safety(format!(
                    "session `{}` has a running agent",
                    s.slug
                )));
            }
            let path = s.path.to_path()?;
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
        }
        for &i in &indexes {
            let remote = args
                .remote
                .as_ref()
                .unwrap_or(&state.sessions[i].remote)
                .clone();
            let base = args
                .base
                .as_ref()
                .unwrap_or(&state.sessions[i].base_branch)
                .clone();
            let path = state.sessions[i].path.to_path()?;
            if args.dry_run {
                println!(
                    "would fetch {remote} and rebase {} onto {remote}/{base}",
                    state.sessions[i].slug
                );
                continue;
            }
            if fetched.insert(remote.clone()) {
                self.git.run(
                    &self.repo.main_root,
                    &["fetch".into(), "--".into(), remote.clone().into()],
                )?;
            }
            let upstream = format!("{remote}/{base}");
            self.git.run(&path, &["rebase".into(), upstream.clone().into()]).map_err(|e| Error::Message(format!("rebase stopped in `{}`; resolve conflicts then run `git rebase --continue`, or `git rebase --abort`: {e}", state.sessions[i].slug)))?;
            state.sessions[i].base_branch = base;
            state.sessions[i].remote = remote;
            state.sessions[i].base_commit = self
                .git
                .text(&path, &["rev-parse", &format!("{}^{{commit}}", upstream)])?;
            state.sessions[i].last_sync_at = Some(now());
            state.sessions[i].last_result = "synced".into();
        }
        if !args.dry_run {
            self.store.save(&state)?;
        }
        Ok(())
    }

    pub fn stop(&self, args: StopArgs) -> Result<()> {
        let _lock = self.store.lock()?;
        let mut state = self.store.load()?;
        let i = session_index(&state, &args.name)
            .ok_or_else(|| Error::SessionNotFound(args.name.clone()))?;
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

    pub fn cleanup(&self, args: CleanupArgs) -> Result<()> {
        if !args.yes && !args.dry_run {
            return Err(Error::Message(
                "cleanup requires confirmation; rerun with --yes after reviewing the target".into(),
            ));
        }
        if args.prune_orphans {
            if args.dry_run {
                println!("would run git worktree prune --dry-run");
            } else {
                self.git
                    .command(&self.repo.main_root, &["worktree", "prune"])?;
            }
            return Ok(());
        }
        let _lock = self.store.lock()?;
        let mut state = self.store.load()?;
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
        let mut remove = vec![];
        for i in indexes {
            let s = &state.sessions[i];
            let path = s.path.to_path()?;
            if s.runner_pid.is_some() {
                if args.merged {
                    continue;
                }
                return Err(Error::Safety("agent is still running".into()));
            }
            ensure_no_operation(&self.git, &path)?;
            if !args.force_dirty && ensure_clean(&self.git, &path).is_err() {
                if args.merged {
                    continue;
                }
                return Err(Error::Safety(
                    "worktree is dirty; use --force-dirty to authorize removal".into(),
                ));
            }
            let upstream = format!("{}/{}", s.remote, s.base_branch);
            let merged = self.git.success(
                &self.repo.main_root,
                &[
                    "merge-base".into(),
                    "--is-ancestor".into(),
                    s.branch.clone().into(),
                    upstream.into(),
                ],
            )?;
            if !merged && !args.force_unmerged {
                if args.merged {
                    continue;
                }
                return Err(Error::Safety(
                    "branch is not merged into its recorded base; use --force-unmerged".into(),
                ));
            }
            println!("remove {} ({})", s.slug, path.display());
            if !args.dry_run {
                let mut cmd = vec!["worktree".into(), "remove".into()];
                if args.force_dirty {
                    cmd.push("--force".into());
                }
                cmd.push(path.as_os_str().into());
                self.git.run(&self.repo.main_root, &cmd)?;
                if !args.keep_branch {
                    self.git.run(
                        &self.repo.main_root,
                        &[
                            "branch".into(),
                            if args.force_unmerged { "-D" } else { "-d" }.into(),
                            s.branch.clone().into(),
                        ],
                    )?;
                }
                remove.push(i);
            }
        }
        if !args.dry_run {
            for i in remove.into_iter().rev() {
                state.sessions.remove(i);
            }
            self.store.save(&state)?;
            let container = self.container_path()?;
            if container.is_dir() && fs::read_dir(&container)?.next().is_none() {
                fs::remove_dir(container)?;
            }
        }
        Ok(())
    }

    pub fn doctor(&self, args: DoctorArgs) -> Result<()> {
        let state = self.store.load()?;
        let inventory = self.git.worktrees(&self.repo.main_root)?;
        let terminal = NativeTerminal::from_config(&self.config, None)?;
        let mut issues = 0;
        println!("ok git repository: {}", self.repo.main_root.display());
        if terminal.available() {
            println!("ok terminal: {}", terminal.executable().unwrap_or("none"));
        } else {
            issues += 1;
            println!(
                "missing terminal: {}",
                terminal.executable().unwrap_or("none")
            );
        }
        for name in self.config.agents.keys() {
            let (exe, _) = self.config.agent(name)?;
            if executable_exists(&exe) {
                println!("ok agent {name}: {exe}");
            } else {
                println!("optional agent not found {name}: {exe}");
            }
        }
        match self.resolve_agent(None) {
            Ok(name) => println!("ok selected default agent: {name}"),
            Err(error) => {
                issues += 1;
                println!("missing usable default agent: {error}");
            }
        }
        for s in &state.sessions {
            let path = s.path.to_path()?;
            if !path.exists() || !inventory.iter().any(|w| same_path(&w.path, &path)) {
                issues += 1;
                println!("stale session {}: {}", s.slug, path.display());
            }
        }
        #[cfg(windows)]
        {
            let long = self
                .git
                .text(&self.repo.main_root, &["config", "--get", "core.longpaths"])
                .unwrap_or_default();
            if long != "true" {
                println!("warning: Git core.longpaths is not enabled");
            }
        }
        #[cfg(target_os = "linux")]
        if std::env::var_os("DISPLAY").is_none() && std::env::var_os("WAYLAND_DISPLAY").is_none() {
            println!("warning: no graphical desktop session detected");
        }
        if args.repair {
            if !args.yes {
                return Err(Error::Message("doctor repair requires --yes".into()));
            }
            self.git
                .command(&self.repo.main_root, &["worktree", "prune"])?;
            println!("repaired stale Git worktree metadata");
        }
        if issues > 0 {
            return Err(Error::Message(format!("doctor found {issues} issue(s)")));
        }
        Ok(())
    }

    pub fn run_agent(&self, args: RunArgs) -> Result<()> {
        let lock = self.store.lock()?;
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
            Err(Error::Message(format!("agent exited with status {code}")))
        }
    }

    fn resolve_agent(&self, requested: Option<&str>) -> Result<String> {
        let selection = requested.unwrap_or(&self.config.default_agent);
        if selection != "auto" {
            let (executable, _) = self.config.agent(selection)?;
            if !executable_exists(&executable) {
                return Err(Error::MissingExecutable(executable));
            }
            return Ok(selection.to_owned());
        }

        for candidate in ["codex", "claude"] {
            if let Ok((executable, _)) = self.config.agent(candidate) {
                if executable_exists(&executable) {
                    return Ok(candidate.to_owned());
                }
            }
        }
        Err(Error::Message(
            "automatic agent detection tried Codex and Claude, but neither executable was found on PATH; install one or use --agent with a configured adapter".into(),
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
        if ["CON", "PRN", "AUX", "NUL"].contains(&stem.as_str())
            || (stem.len() == 4
                && (["COM", "LPT"].contains(&&stem[..3]))
                && stem.as_bytes()[3].is_ascii_digit()
                && stem.as_bytes()[3] != b'0')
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
    if git
        .command(
            path,
            &["status", "--porcelain=v1", "-z", "--ignored=matching"],
        )?
        .is_empty()
    {
        Ok(())
    } else {
        Err(Error::Safety(format!(
            "worktree is dirty: {}",
            path.display()
        )))
    }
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
}
