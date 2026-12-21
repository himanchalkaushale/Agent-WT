//! End-to-end tests against real Git repositories.
//!
//! Each test gets an isolated repository, home directory, config directory, and
//! state directory. A process-wide mutex serializes tests because the CLI reads
//! its locations from environment variables.

use fs2::FileExt;
#[cfg(windows)]
use std::process::Child;
use std::{
    env,
    ffi::OsString,
    fs,
    io::{BufRead, BufReader, Read, Write},
    path::{Path, PathBuf},
    process::{Command, Output, Stdio},
    sync::Mutex,
};

static ENV_LOCK: Mutex<()> = Mutex::new(());

struct TestRepo {
    _guard: std::sync::MutexGuard<'static, ()>,
    root: PathBuf,
    repo: PathBuf,
    home: PathBuf,
    state: PathBuf,
    config: PathBuf,
    git_config: PathBuf,
}

impl TestRepo {
    fn new(name: &str) -> Self {
        let guard = ENV_LOCK.lock().unwrap_or_else(|error| error.into_inner());
        let root = env::temp_dir().join(format!("agentwt-it-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        let repo = root.join("repo");
        fs::create_dir_all(&repo).unwrap();
        let home = root.join("home");
        fs::create_dir_all(&home).unwrap();
        let state = root.join("state");
        fs::create_dir_all(&state).unwrap();
        let config = root.join("config");
        fs::create_dir_all(&config).unwrap();
        let git_config = root.join("gitconfig");
        fs::write(&git_config, "").unwrap();
        let this = Self {
            _guard: guard,
            root,
            repo,
            home,
            state,
            config,
            git_config,
        };
        this.git(&["init", "-b", "main"]);
        fs::write(this.repo.join("README.md"), "hello\n").unwrap();
        this.git(&["add", "."]);
        this.git(&["commit", "-m", "initial"]);
        this
    }

    fn envs(&self) -> Vec<(String, OsString)> {
        vec![
            ("HOME".into(), self.home.clone().into_os_string()),
            ("USERPROFILE".into(), self.home.clone().into_os_string()),
            ("XDG_STATE_HOME".into(), self.state.clone().into_os_string()),
            ("LOCALAPPDATA".into(), self.state.clone().into_os_string()),
            (
                "XDG_CONFIG_HOME".into(),
                self.config.clone().into_os_string(),
            ),
            ("APPDATA".into(), self.config.clone().into_os_string()),
            ("GIT_CONFIG_NOSYSTEM".into(), "1".into()),
            (
                "GIT_CONFIG_GLOBAL".into(),
                self.git_config.clone().into_os_string(),
            ),
            ("GIT_AUTHOR_NAME".into(), "Test".into()),
            ("GIT_AUTHOR_EMAIL".into(), "test@example.com".into()),
            ("GIT_COMMITTER_NAME".into(), "Test".into()),
            ("GIT_COMMITTER_EMAIL".into(), "test@example.com".into()),
        ]
    }

    fn git(&self, args: &[&str]) -> Output {
        self.git_in(&self.repo, args)
    }

    fn git_in(&self, cwd: &Path, args: &[&str]) -> Output {
        let output = Command::new("git")
            .args(args)
            .current_dir(cwd)
            .envs(self.envs())
            .output()
            .expect("git should be installed");
        assert!(
            output.status.success(),
            "git {args:?} failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        output
    }

    fn agentwt(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_agentwt"))
            .args(args)
            .current_dir(&self.repo)
            .envs(self.envs())
            .output()
            .expect("agentwt binary should run")
    }

    fn agentwt_ok(&self, args: &[&str]) -> Output {
        let output = self.agentwt(args);
        assert!(
            output.status.success(),
            "agentwt {args:?} failed ({}):\nstdout: {}\nstderr: {}",
            output.status,
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        output
    }

    fn write_config(&self, body: &str) {
        fs::write(self.repo.join(".agentwt.toml"), body).unwrap();
    }

    fn list_json(&self) -> serde_json::Value {
        let output = self.agentwt_ok(&["list", "--json"]);
        serde_json::from_slice(&output.stdout).expect("list --json should be valid JSON")
    }

    fn session_id(&self, name: &str) -> String {
        self.list_json()
            .as_array()
            .unwrap()
            .iter()
            .find(|row| row["name"] == name)
            .and_then(|row| row["id"].as_str())
            .expect("session id")
            .to_owned()
    }

    fn worktree_path(&self, name: &str) -> PathBuf {
        self.list_json()
            .as_array()
            .unwrap()
            .iter()
            .find(|row| row["name"] == name)
            .and_then(|row| row["path"].as_str())
            .map(PathBuf::from)
            .expect("worktree path")
    }
}

impl Drop for TestRepo {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

fn find_state_file(root: &Path) -> PathBuf {
    let mut stack = vec![root.to_owned()];
    while let Some(dir) = stack.pop() {
        for entry in fs::read_dir(&dir).unwrap() {
            let entry = entry.unwrap();
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else if path.file_name().and_then(|name| name.to_str()) == Some("state.json") {
                return path;
            }
        }
    }
    panic!("state.json not found under {}", root.display());
}

#[test]
fn start_list_and_cleanup_round_trip() {
    let repo = TestRepo::new("round-trip");
    repo.write_config("[agents.fake]\nexecutable = \"git\"\nargs = []\n");

    repo.agentwt_ok(&["start", "task", "--no-launch", "--agent", "fake"]);
    let path = repo.worktree_path("task");
    assert!(path.is_dir());
    assert!(
        !repo
            .git(&["branch", "--list", "agent/task"])
            .stdout
            .is_empty()
    );

    let rows = repo.list_json();
    assert_eq!(rows[0]["name"], "task");
    assert_eq!(rows[0]["agent_status"], "created");
    assert!(!rows[0]["id"].as_str().unwrap().is_empty());

    repo.agentwt_ok(&["cleanup", "task", "--force-unmerged", "--yes"]);
    assert!(!path.exists());
    assert!(repo.list_json().as_array().unwrap().is_empty());
    assert!(
        repo.git(&["branch", "--list", "agent/task"])
            .stdout
            .is_empty()
    );
}

#[test]
fn start_refuses_dirty_source_unless_allowed() {
    let repo = TestRepo::new("dirty");
    repo.write_config("[agents.fake]\nexecutable = \"git\"\nargs = []\n");
    fs::write(repo.repo.join("README.md"), "changed\n").unwrap();

    let output = repo.agentwt(&["start", "dirty", "--no-launch", "--agent", "fake"]);
    assert_eq!(output.status.code(), Some(3));
    assert!(String::from_utf8_lossy(&output.stderr).contains("dirty"));

    repo.agentwt_ok(&[
        "start",
        "dirty",
        "--no-launch",
        "--agent",
        "fake",
        "--allow-dirty",
    ]);
    repo.agentwt_ok(&["cleanup", "dirty", "--force-unmerged", "--yes"]);
}

#[test]
fn sync_rebases_onto_updated_base() {
    let repo = TestRepo::new("sync");
    let origin = repo.root.join("origin.git");
    repo.git(&["init", "--bare", origin.to_str().unwrap()]);
    repo.git(&["remote", "add", "origin", origin.to_str().unwrap()]);
    repo.git(&["push", "-u", "origin", "main"]);
    repo.write_config("[agents.fake]\nexecutable = \"git\"\nargs = []\n");

    repo.agentwt_ok(&["start", "task", "--no-launch", "--agent", "fake"]);
    let worktree = repo.worktree_path("task");
    fs::write(worktree.join("task.txt"), "task\n").unwrap();
    repo.git_in(&worktree, &["add", "."]);
    repo.git_in(&worktree, &["commit", "-m", "task change"]);

    fs::write(repo.repo.join("main.txt"), "main\n").unwrap();
    repo.git(&["add", "."]);
    repo.git(&["commit", "-m", "main change"]);
    repo.git(&["push", "origin", "main"]);

    repo.agentwt_ok(&["sync", "task"]);
    let log = repo.git_in(&worktree, &["log", "--format=%s"]);
    let log = String::from_utf8_lossy(&log.stdout);
    assert!(log.contains("task change"), "{log}");
    assert!(log.contains("main change"), "{log}");

    repo.agentwt_ok(&["cleanup", "task", "--force-unmerged", "--yes"]);
}

#[test]
fn cleanup_refuses_unmerged_branch() {
    let repo = TestRepo::new("unmerged");
    repo.write_config("[agents.fake]\nexecutable = \"git\"\nargs = []\n");
    repo.agentwt_ok(&["start", "task", "--no-launch", "--agent", "fake"]);

    // A branch that points at the base commit is merged. Add a commit so the
    // refusal below is about unmerged work, not about a missing remote ref.
    let worktree = repo.worktree_path("task");
    fs::write(worktree.join("task.txt"), "task\n").unwrap();
    repo.git_in(&worktree, &["add", "."]);
    repo.git_in(&worktree, &["commit", "-m", "task change"]);

    let output = repo.agentwt(&["cleanup", "task", "--yes"]);
    assert_eq!(output.status.code(), Some(3));
    assert!(String::from_utf8_lossy(&output.stderr).contains("not merged"));

    repo.agentwt_ok(&["cleanup", "task", "--force-unmerged", "--yes"]);
}

#[test]
fn cleanup_works_without_a_remote() {
    let repo = TestRepo::new("cleanup-local");
    repo.write_config("[agents.fake]\nexecutable = \"git\"\nargs = []\n");
    repo.agentwt_ok(&["start", "task", "--no-launch", "--agent", "fake"]);
    let path = repo.worktree_path("task");

    // No remote is configured. The branch has no new commits, so it is merged
    // into the local base and cleanup must not require --force-unmerged just
    // because `origin/main` does not exist.
    repo.agentwt_ok(&["cleanup", "task", "--yes"]);
    assert!(!path.exists());
}

#[test]
fn snapshot_reports_whether_the_worktree_is_present() {
    let repo = TestRepo::new("present");
    repo.write_config("[agents.fake]\nexecutable = \"git\"\nargs = []\n");
    repo.agentwt_ok(&["start", "task", "--no-launch", "--agent", "fake"]);

    let rows = repo.list_json();
    assert_eq!(rows[0]["present"], true);

    fs::remove_dir_all(repo.worktree_path("task")).unwrap();
    let rows = repo.list_json();
    assert_eq!(rows[0]["present"], false);
}

#[test]
fn reconcile_drops_stale_records_and_gc_prunes() {
    let repo = TestRepo::new("reconcile");
    repo.write_config("[agents.fake]\nexecutable = \"git\"\nargs = []\n");
    repo.agentwt_ok(&["start", "task", "--no-launch", "--agent", "fake"]);
    let path = repo.worktree_path("task");
    fs::remove_dir_all(&path).unwrap();

    let output = repo.agentwt_ok(&["reconcile", "--drop-stale", "--yes"]);
    assert!(String::from_utf8_lossy(&output.stdout).contains("dropped stale session"));
    assert!(repo.list_json().as_array().unwrap().is_empty());

    repo.agentwt_ok(&["gc", "--yes"]);
    let worktrees = repo.git(&["worktree", "list", "--porcelain"]);
    assert!(!String::from_utf8_lossy(&worktrees.stdout).contains("task"));
}

#[test]
fn plan_start_is_read_only_json() {
    let repo = TestRepo::new("plan");
    repo.write_config("[agents.fake]\nexecutable = \"git\"\nargs = []\n");

    let output = repo.agentwt_ok(&["plan", "start", "task", "--no-launch", "--agent", "fake"]);
    let plan: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(plan["branch"], "agent/task");
    assert!(plan["actions"].as_array().unwrap().len() >= 2);
    assert!(!repo.root.join(".repo.agentwt").join("task").exists());
    assert!(repo.list_json().as_array().unwrap().is_empty());
}

#[test]
fn plan_cleanup_lists_actions_without_removing() {
    let repo = TestRepo::new("plan-cleanup");
    repo.write_config("[agents.fake]\nexecutable = \"git\"\nargs = []\n");
    repo.agentwt_ok(&["start", "task", "--no-launch", "--agent", "fake"]);
    let path = repo.worktree_path("task");

    let output = repo.agentwt_ok(&["plan", "cleanup", "task", "--force-unmerged"]);
    let plan: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(plan["sessions"][0]["session"], "task");
    assert!(path.is_dir());

    repo.agentwt_ok(&["cleanup", "task", "--force-unmerged", "--yes"]);
}

#[test]
fn run_propagates_agent_exit_code() {
    let repo = TestRepo::new("exit-code");
    if cfg!(windows) {
        repo.write_config(
            "[agents.fake]\nexecutable = \"cmd\"\nargs = [\"/c\", \"ping -n 2 127.0.0.1 >nul & exit 7\"]\n",
        );
    } else {
        repo.write_config(
            "[agents.fake]\nexecutable = \"sh\"\nargs = [\"-c\", \"sleep 0.2; exit 7\"]\n",
        );
    }
    repo.agentwt_ok(&["start", "task", "--no-launch", "--agent", "fake"]);
    let id = repo.session_id("task");

    let output = repo.agentwt(&["_run", &id]);
    assert_eq!(output.status.code(), Some(7));
    let rows = repo.list_json();
    assert_eq!(rows[0]["agent_status"], "exited:7");

    repo.agentwt_ok(&["cleanup", "task", "--force-unmerged", "--yes"]);
}

#[test]
fn stale_runner_is_reported_and_cleared() {
    let repo = TestRepo::new("stale-runner");
    repo.write_config("[agents.fake]\nexecutable = \"git\"\nargs = []\n");
    repo.agentwt_ok(&["start", "task", "--no-launch", "--agent", "fake"]);
    let state_file = find_state_file(&repo.state);
    let mut value: serde_json::Value =
        serde_json::from_slice(&fs::read(&state_file).unwrap()).unwrap();
    value["sessions"][0]["runner_pid"] = serde_json::json!(std::process::id());
    value["sessions"][0]["process_identity"] = serde_json::json!(0);
    value["sessions"][0]["last_result"] = serde_json::json!("running");
    fs::write(&state_file, serde_json::to_vec_pretty(&value).unwrap()).unwrap();

    let rows = repo.list_json();
    assert_eq!(rows[0]["agent_status"], "stale-runner");

    let output = repo.agentwt_ok(&["stop", "task"]);
    assert!(String::from_utf8_lossy(&output.stdout).contains("cleared stale runner"));
    let rows = repo.list_json();
    assert_eq!(rows[0]["agent_status"], "stale-runner-cleared");

    repo.agentwt_ok(&["cleanup", "task", "--force-unmerged", "--yes"]);
}

#[test]
fn plan_sync_is_read_only_json() {
    let repo = TestRepo::new("plan-sync");
    repo.write_config("[agents.fake]\nexecutable = \"git\"\nargs = []\n");
    repo.agentwt_ok(&["start", "task", "--no-launch", "--agent", "fake"]);

    let output = repo.agentwt_ok(&["plan", "sync", "task"]);
    let plan: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(plan["sessions"][0]["session"], "task");
    assert!(plan["actions"][0].as_str().unwrap().contains("rebase"));

    repo.agentwt_ok(&["cleanup", "task", "--force-unmerged", "--yes"]);
}

#[test]
fn plan_prune_orphans_is_json() {
    let repo = TestRepo::new("plan-prune");
    let output = repo.agentwt_ok(&["plan", "cleanup", "--prune-orphans"]);
    let plan: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(plan["actions"][0], "run git worktree prune");
}

#[test]
fn reconcile_does_not_drop_a_present_but_unregistered_worktree() {
    let repo = TestRepo::new("unregistered");
    repo.write_config("[agents.fake]\nexecutable = \"git\"\nargs = []\n");
    repo.agentwt_ok(&["start", "task", "--no-launch", "--agent", "fake"]);
    let path = repo.worktree_path("task");
    fs::remove_dir_all(repo.repo.join(".git").join("worktrees").join("task")).unwrap();

    let output = repo.agentwt_ok(&["reconcile", "--drop-stale", "--yes"]);
    assert!(String::from_utf8_lossy(&output.stdout).contains("not registered with Git"));
    assert_eq!(repo.list_json().as_array().unwrap().len(), 1);

    fs::remove_dir_all(&path).unwrap();
    repo.agentwt_ok(&["reconcile", "--drop-stale", "--yes"]);
    assert!(repo.list_json().as_array().unwrap().is_empty());
    repo.agentwt_ok(&["gc", "--yes"]);
}

#[test]
fn aliases_and_short_flags_work() {
    let repo = TestRepo::new("aliases");
    repo.write_config("[agents.fake]\nexecutable = \"git\"\nargs = []\n");

    // `new` = start, `-N` = --no-launch, `-a` = --agent
    repo.agentwt_ok(&["new", "task", "-N", "-a", "fake"]);

    // `ls` = list, `-j` = --json
    let output = repo.agentwt_ok(&["ls", "-j"]);
    let rows: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(rows[0]["name"], "task");

    // `rm` = cleanup, `-U` = --force-unmerged, `-y` = --yes
    repo.agentwt_ok(&["rm", "task", "-U", "-y"]);
    assert!(repo.list_json().as_array().unwrap().is_empty());
}

#[test]
fn no_args_prints_help() {
    let output = Command::new(env!("CARGO_BIN_EXE_agentwt"))
        .output()
        .expect("agentwt binary should run");
    assert!(output.status.success());
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(text.contains("COMMAND MAP"));
    assert!(text.contains("QUICK START"));
}

#[test]
fn help_is_detailed_and_shows_aliases() {
    let output = Command::new(env!("CARGO_BIN_EXE_agentwt"))
        .arg("--help")
        .output()
        .expect("agentwt binary should run");
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(text.contains("COMMAND MAP"));
    assert!(text.contains("[aliases: new, create]"));

    let output = Command::new(env!("CARGO_BIN_EXE_agentwt"))
        .args(["start", "--help"])
        .output()
        .expect("agentwt binary should run");
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(text.contains("NOTES:"));
    assert!(text.contains("SEE ALSO:"));
    assert!(text.contains("-N, --no-launch"));
    assert!(text.contains("-a, --agent"));
}

#[test]
fn agents_lists_builtins_and_custom_adapters() {
    let repo = TestRepo::new("agents");
    repo.write_config(
        "[agents.fake]\nexecutable = \"git\"\nargs = []\npriority = 5\naliases = [\"f\"]\n",
    );
    let output = repo.agentwt_ok(&["agents", "--json"]);
    let rows: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let rows = rows.as_array().unwrap();
    assert!(rows.iter().any(|row| row["name"] == "codex"));
    let fake = rows.iter().find(|row| row["name"] == "fake").unwrap();
    assert_eq!(fake["available"], true);
    assert_eq!(fake["priority"], 5);
    assert_eq!(fake["aliases"][0], "f");
    assert!(fake["resolved"].as_str().unwrap().contains("git"));
}

#[test]
fn agent_alias_and_worktree_template_work() {
    let repo = TestRepo::new("agent-template");
    repo.write_config(
        "[agents.fake]\nexecutable = \"git\"\nargs = [\"-C\", \"{worktree}\", \"status\"]\naliases = [\"f\"]\n",
    );
    repo.agentwt_ok(&["start", "task", "-N", "-a", "f"]);
    let id = repo.session_id("task");
    let output = repo.agentwt(&["_run", &id]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let rows = repo.list_json();
    assert_eq!(rows[0]["agent_status"], "exited:0");
    repo.agentwt_ok(&["cleanup", "task", "-U", "-y"]);
}

#[test]
fn agent_workdir_is_used() {
    let repo = TestRepo::new("agent-workdir");
    fs::create_dir_all(repo.repo.join("sub")).unwrap();
    fs::write(repo.repo.join("sub/file.txt"), "x\n").unwrap();
    repo.git(&["add", "."]);
    repo.git(&["commit", "-m", "sub"]);
    repo.write_config(
        "[agents.fake]\nexecutable = \"git\"\nargs = [\"status\"]\nworkdir = \"sub\"\n",
    );
    repo.agentwt_ok(&["start", "task", "-N", "-a", "fake"]);
    let id = repo.session_id("task");
    let output = repo.agentwt(&["_run", &id]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    repo.agentwt_ok(&["cleanup", "task", "-U", "-y"]);
}

#[test]
fn agent_env_is_applied() {
    let repo = TestRepo::new("agent-env");
    if cfg!(windows) {
        repo.write_config(
            "[agents.fake]\nexecutable = \"cmd\"\nargs = ['/c', 'if defined AGENTWT_TEST (exit 0) else (exit 9)']\nenv = { AGENTWT_TEST = \"1\" }\n",
        );
    } else {
        repo.write_config(
            "[agents.fake]\nexecutable = \"sh\"\nargs = ['-c', 'test -n \"$AGENTWT_TEST\"']\nenv = { AGENTWT_TEST = \"1\" }\n",
        );
    }
    repo.agentwt_ok(&["start", "task", "-N", "-a", "fake"]);
    let id = repo.session_id("task");
    let output = repo.agentwt(&["_run", &id]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    repo.agentwt_ok(&["cleanup", "task", "-U", "-y"]);
}

#[test]
fn state_version_is_migrated_and_future_versions_are_rejected() {
    let repo = TestRepo::new("state-version");
    repo.write_config("[agents.fake]\nexecutable = \"git\"\nargs = []\n");
    repo.agentwt_ok(&["start", "task", "--no-launch", "--agent", "fake"]);
    let state_file = find_state_file(&repo.state);

    let mut value: serde_json::Value =
        serde_json::from_slice(&fs::read(&state_file).unwrap()).unwrap();
    value["version"] = serde_json::json!(1);
    for session in value["sessions"].as_array_mut().unwrap() {
        let object = session.as_object_mut().unwrap();
        object.remove("agent_args");
        object.remove("terminal");
    }
    fs::write(&state_file, serde_json::to_vec_pretty(&value).unwrap()).unwrap();
    let rows = repo.list_json();
    assert_eq!(rows[0]["name"], "task");

    value["version"] = serde_json::json!(99);
    fs::write(&state_file, serde_json::to_vec_pretty(&value).unwrap()).unwrap();
    let output = repo.agentwt(&["list", "--json"]);
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("unsupported version"));

    value["version"] = serde_json::json!(2);
    fs::write(&state_file, serde_json::to_vec_pretty(&value).unwrap()).unwrap();
    repo.agentwt_ok(&["cleanup", "task", "--force-unmerged", "--yes"]);
}

#[test]
fn snapshot_includes_repo_worktrees_agents_and_doctor() {
    let repo = TestRepo::new("snapshot");
    repo.write_config("[agents.fake]\nexecutable = \"git\"\nargs = []\n");
    repo.agentwt_ok(&["start", "task", "-N", "-a", "fake"]);
    let output = repo.agentwt_ok(&["snapshot"]);
    let value: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("snapshot should be valid JSON");
    assert_eq!(value["repo"]["name"], "repo");
    assert_eq!(value["worktrees"][0]["name"], "task");
    assert_eq!(value["worktrees"][0]["managed"], true);
    assert!(
        value["agents"]
            .as_array()
            .unwrap()
            .iter()
            .any(|agent| agent["name"] == "fake")
    );
    assert!(
        value["doctor"]["repository"]
            .as_str()
            .unwrap()
            .contains("repo")
    );
    repo.agentwt_ok(&["cleanup", "task", "-U", "-y"]);
}

#[test]
fn list_pr_degrades_without_a_remote() {
    let repo = TestRepo::new("list-pr");
    repo.write_config("[agents.fake]\nexecutable = \"git\"\nargs = []\n");
    repo.agentwt_ok(&["start", "task", "-N", "-a", "fake"]);
    let output = repo.agentwt_ok(&["list", "--json", "--pr"]);
    let rows: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("list --json should be valid JSON");
    assert!(rows[0]["pr"].is_null());
    assert!(
        rows[0]["pr_reason"]
            .as_str()
            .unwrap()
            .contains("remote `origin` is not configured")
    );
    repo.agentwt_ok(&["cleanup", "task", "-U", "-y"]);
}

struct ServerGuard {
    child: std::process::Child,
    port: u16,
}

impl Drop for ServerGuard {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn start_server(repo: &TestRepo) -> ServerGuard {
    let mut child = Command::new(env!("CARGO_BIN_EXE_agentwt"))
        .args(["serve", "--port", "0", "--token", "test-token"])
        .current_dir(&repo.repo)
        .envs(repo.envs())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("serve should start");
    let stdout = child.stdout.take().expect("serve stdout");
    let mut reader = BufReader::new(stdout);
    let mut line = String::new();
    reader.read_line(&mut line).expect("read serve url");
    let mut second = String::new();
    let _ = reader.read_line(&mut second);
    let url = line
        .trim()
        .strip_prefix("agentwt web UI: ")
        .expect("serve url prefix");
    let port = url
        .split(':')
        .nth(2)
        .and_then(|rest| rest.split('/').next())
        .and_then(|port| port.parse().ok())
        .expect("serve port");
    for _ in 0..50 {
        if std::net::TcpStream::connect(("127.0.0.1", port)).is_ok() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    ServerGuard { child, port }
}

fn http_request(
    port: u16,
    method: &str,
    path: &str,
    token: Option<&str>,
    body: Option<&str>,
) -> (u16, String) {
    let mut stream = std::net::TcpStream::connect(("127.0.0.1", port)).expect("connect to server");
    let token_header = token
        .map(|token| format!("X-Agentwt-Token: {token}\r\n"))
        .unwrap_or_default();
    let body = body.unwrap_or("");
    let request = format!(
        "{method} {path} HTTP/1.1\r\nHost: 127.0.0.1\r\n{token_header}Content-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    stream.write_all(request.as_bytes()).expect("write request");
    let mut response = String::new();
    stream.read_to_string(&mut response).expect("read response");
    let status = response
        .lines()
        .next()
        .and_then(|line| line.split_whitespace().nth(1))
        .and_then(|code| code.parse().ok())
        .expect("status code");
    let body = response
        .split("\r\n\r\n")
        .nth(1)
        .unwrap_or_default()
        .to_owned();
    (status, body)
}

#[test]
fn serve_requires_token_and_exposes_snapshot() {
    let repo = TestRepo::new("serve");
    repo.write_config("[agents.fake]\nexecutable = \"git\"\nargs = []\n");
    repo.agentwt_ok(&["start", "task", "-N", "-a", "fake"]);
    let server = start_server(&repo);

    let (status, body) = http_request(server.port, "GET", "/api/health", None, None);
    assert_eq!(status, 200);
    assert!(body.contains("\"ok\":true"));

    let (status, _) = http_request(server.port, "GET", "/api/snapshot", None, None);
    assert_eq!(status, 401);

    let (status, body) = http_request(
        server.port,
        "GET",
        "/api/snapshot",
        Some("test-token"),
        None,
    );
    assert_eq!(status, 200);
    assert!(body.contains("\"name\":\"task\""));

    let (status, body) = http_request(
        server.port,
        "POST",
        "/api/actions/start",
        Some("test-token"),
        Some(r#"{"name":"web-task","no_launch":true,"agent":"fake"}"#),
    );
    assert_eq!(status, 200);
    assert!(body.contains("\"ok\":true"));

    let (status, body) = http_request(
        server.port,
        "GET",
        "/api/snapshot",
        Some("test-token"),
        None,
    );
    assert_eq!(status, 200);
    assert!(body.contains("\"name\":\"web-task\""));

    repo.agentwt_ok(&["cleanup", "web-task", "--force-unmerged", "--yes"]);
    repo.agentwt_ok(&["cleanup", "task", "--force-unmerged", "--yes"]);
}

#[test]
fn merge_preview_detects_clean_and_conflicting_branches() {
    let repo = TestRepo::new("merge-preview");
    repo.write_config("[agents.fake]\nexecutable = \"git\"\nargs = []\n");
    repo.agentwt_ok(&["start", "clean", "--no-launch", "--agent", "fake"]);
    repo.agentwt_ok(&["start", "dirty", "--no-launch", "--agent", "fake"]);

    // A clean change adds a file that main does not touch.
    let clean_path = repo.worktree_path("clean");
    fs::write(clean_path.join("clean.txt"), "clean\n").unwrap();
    repo.git_in(&clean_path, &["add", "."]);
    repo.git_in(&clean_path, &["commit", "-m", "clean change"]);

    // A conflicting change edits the same line as main.
    let dirty_path = repo.worktree_path("dirty");
    fs::write(dirty_path.join("README.md"), "branch change\n").unwrap();
    repo.git_in(&dirty_path, &["add", "."]);
    repo.git_in(&dirty_path, &["commit", "-m", "dirty change"]);
    fs::write(repo.repo.join("README.md"), "main change\n").unwrap();
    repo.git(&["add", "."]);
    repo.git(&["commit", "-m", "main change"]);

    let output = repo.agentwt_ok(&["merge", "clean", "--into", "main", "--preview"]);
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(text.contains("merges cleanly"), "unexpected output: {text}");

    let output = repo.agentwt_ok(&["merge", "dirty", "--into", "main", "--preview"]);
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(text.contains("conflicts"), "unexpected output: {text}");
    assert!(text.contains("README.md"), "unexpected output: {text}");
}

#[test]
fn merge_refuses_a_dirty_target_and_never_pushes() {
    let repo = TestRepo::new("merge-safety");
    repo.write_config("[agents.fake]\nexecutable = \"git\"\nargs = []\n");
    repo.agentwt_ok(&["start", "task", "--no-launch", "--agent", "fake"]);
    let path = repo.worktree_path("task");
    fs::write(path.join("task.txt"), "task\n").unwrap();
    repo.git_in(&path, &["add", "."]);
    repo.git_in(&path, &["commit", "-m", "task change"]);

    fs::write(repo.repo.join("README.md"), "dirty\n").unwrap();
    let output = repo.agentwt(&["merge", "task", "--into", "main"]);
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("dirty"), "unexpected stderr: {stderr}");

    repo.git(&["checkout", "--", "README.md"]);
    let output = repo.agentwt_ok(&["merge", "task", "--into", "main"]);
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(text.contains("local only"), "unexpected output: {text}");
    assert!(
        text.contains("agentwt push"),
        "merge should mention the separate push step: {text}"
    );
    let message = repo.git(&["log", "-1", "--pretty=%s"]);
    assert!(
        String::from_utf8_lossy(&message.stdout).contains("Merge branch"),
        "expected a merge commit"
    );
}

#[test]
fn merge_refuses_while_the_session_agent_is_running() {
    let repo = TestRepo::new("merge-running");
    repo.write_config("[agents.slow]\nexecutable = \"git\"\nargs = [\"log\", \"-1\"]\n");
    repo.agentwt_ok(&["start", "task", "--no-launch", "--agent", "slow"]);
    let id = repo.session_id("task");

    let state_file = find_state_file(&repo.state);
    let mut value: serde_json::Value =
        serde_json::from_slice(&fs::read(&state_file).unwrap()).unwrap();
    let pid = std::process::id();
    let identity = agentwt::platform::process_identity(pid).unwrap();
    for session in value["sessions"].as_array_mut().unwrap() {
        if session["id"] == id.as_str() {
            session["runner_pid"] = serde_json::json!(pid);
            session["process_identity"] = serde_json::json!(identity);
            session["last_result"] = serde_json::json!("running");
        }
    }
    fs::write(&state_file, serde_json::to_vec(&value).unwrap()).unwrap();

    let output = repo.agentwt(&["merge", "task", "--into", "main", "--preview"]);
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("still running"),
        "unexpected stderr: {stderr}"
    );
}

#[test]
fn diff_includes_untracked_and_modified_files() {
    let repo = TestRepo::new("diff");
    repo.write_config("[agents.fake]\nexecutable = \"git\"\nargs = []\n");
    repo.agentwt_ok(&["start", "task", "--no-launch", "--agent", "fake"]);
    let path = repo.worktree_path("task");
    fs::write(path.join("README.md"), "changed\n").unwrap();
    fs::write(path.join("brand-new.txt"), "new\n").unwrap();

    let output = repo.agentwt_ok(&["diff", "task"]);
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(text.contains("README.md"), "missing tracked file: {text}");
    assert!(
        text.contains("brand-new.txt"),
        "missing untracked file: {text}"
    );
    assert!(text.contains("+changed"), "missing diff body: {text}");

    let output = repo.agentwt_ok(&["diff", "task", "--name-only"]);
    let names = String::from_utf8_lossy(&output.stdout);
    assert!(names.contains("README.md"));
    assert!(names.contains("brand-new.txt"));
}

#[test]
fn logs_record_the_supervised_run() {
    let repo = TestRepo::new("logs");
    repo.write_config("[agents.fake]\nexecutable = \"git\"\nargs = []\n");
    repo.agentwt_ok(&["start", "task", "--no-launch", "--agent", "fake"]);
    let id = repo.session_id("task");

    // `git` with no arguments exits non-zero, which is fine here: the test
    // only checks that the supervisor wrote the launch and exit lines.
    let _ = repo.agentwt(&["_run", &id]);
    let output = repo.agentwt_ok(&["logs", "task"]);
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(text.contains("launching"), "missing launch line: {text}");
    assert!(
        text.contains("exited with code"),
        "missing exit line: {text}"
    );

    let output = repo.agentwt_ok(&["logs", "task", "--path"]);
    let path = String::from_utf8_lossy(&output.stdout);
    assert!(path.trim().ends_with(".log"), "unexpected path: {path}");
}

#[test]
fn prompt_is_stored_and_forwarded_before_agent_args() {
    let repo = TestRepo::new("prompt");
    repo.write_config("[agents.fake]\nexecutable = \"git\"\nargs = []\n");
    repo.agentwt_ok(&[
        "start",
        "task",
        "--no-launch",
        "--agent",
        "fake",
        "--prompt",
        "add tests",
        "--",
        "--flag",
    ]);
    let state_file = find_state_file(&repo.state);
    let value: serde_json::Value = serde_json::from_slice(&fs::read(&state_file).unwrap()).unwrap();
    let session = value["sessions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|session| session["slug"] == "task")
        .expect("session");
    assert_eq!(session["prompt"], "add tests");
    assert_eq!(session["agent_args"][0], "add tests");
    assert_eq!(session["agent_args"][1], "--flag");
}

#[test]
fn serve_exposes_diff_logs_and_merge_preview() {
    let repo = TestRepo::new("serve-extras");
    repo.write_config("[agents.fake]\nexecutable = \"git\"\nargs = []\n");
    repo.agentwt_ok(&["start", "task", "--no-launch", "--agent", "fake"]);
    let path = repo.worktree_path("task");
    fs::write(path.join("change.txt"), "changed\n").unwrap();

    let server = start_server(&repo);
    let token = Some("test-token");

    let (status, body) = http_request(server.port, "GET", "/api/worktrees/task/diff", token, None);
    assert_eq!(status, 200);
    assert!(body.contains("change.txt"), "unexpected body: {body}");
    assert!(body.contains("untracked"), "unexpected body: {body}");

    let (status, body) = http_request(
        server.port,
        "GET",
        "/api/worktrees/task/logs?lines=50",
        token,
        None,
    );
    assert_eq!(status, 200);
    assert!(body.contains("\"lines\""), "unexpected body: {body}");

    let (status, body) = http_request(
        server.port,
        "POST",
        "/api/actions/merge/preview",
        token,
        Some(r#"{"name":"task","target":"main"}"#),
    );
    assert_eq!(status, 200);
    assert!(body.contains("\"clean\":true"), "unexpected body: {body}");

    let (status, _) = http_request(
        server.port,
        "POST",
        "/api/actions/merge/preview",
        None,
        Some(r#"{"name":"task","target":"main"}"#),
    );
    assert_eq!(status, 401);

    let (status, body) = http_request(
        server.port,
        "POST",
        "/api/actions/batch-start",
        token,
        Some(
            r#"{"sessions":[{"name":"b1","no_launch":true,"agent":"fake"},{"name":"b2","no_launch":true,"agent":"fake"}]}"#,
        ),
    );
    assert_eq!(status, 200);
    assert!(body.contains("\"b1\""), "unexpected body: {body}");
    assert!(body.contains("\"b2\""), "unexpected body: {body}");

    let (status, body) = http_request(server.port, "GET", "/api/snapshot", token, None);
    assert_eq!(status, 200);
    assert!(body.contains("\"b1\""), "unexpected body: {body}");
}

#[test]
fn start_creates_an_initial_commit_in_an_empty_repository() {
    let repo = TestRepo::new("empty-history");
    repo.write_config("[agents.fake]\nexecutable = \"git\"\nargs = []\n");
    // Rewind to a repository with no commits at all.
    repo.git(&["update-ref", "-d", "refs/heads/main"]);
    let git_dir = repo.repo.join(".git");
    let _ = fs::remove_file(git_dir.join("HEAD"));
    fs::write(git_dir.join("HEAD"), "ref: refs/heads/main\n").unwrap();
    for entry in fs::read_dir(repo.repo.join(".git").join("refs").join("heads")).unwrap() {
        let _ = fs::remove_file(entry.unwrap().path());
    }

    let output = repo.agentwt_ok(&["start", "task", "--no-launch", "--agent", "fake"]);
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("created initial commit"), "{stdout}");

    let log = repo.git(&["log", "--format=%s"]);
    assert!(String::from_utf8_lossy(&log.stdout).contains("initial commit"));
    assert!(repo.worktree_path("task").is_dir());
    repo.agentwt_ok(&["cleanup", "task", "--yes"]);
}

#[test]
fn plan_start_on_an_empty_repository_stays_read_only() {
    let repo = TestRepo::new("empty-plan");
    repo.write_config("[agents.fake]\nexecutable = \"git\"\nargs = []\n");
    // Rewind to a repository with no commits at all.
    repo.git(&["update-ref", "-d", "refs/heads/main"]);
    let git_dir = repo.repo.join(".git");
    let _ = fs::remove_file(git_dir.join("HEAD"));
    fs::write(git_dir.join("HEAD"), "ref: refs/heads/main\n").unwrap();
    for entry in fs::read_dir(repo.repo.join(".git").join("refs").join("heads")).unwrap() {
        let _ = fs::remove_file(entry.unwrap().path());
    }

    let output = repo.agentwt(&["plan", "start", "task"]);
    assert_eq!(output.status.code(), Some(3));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("no commits yet"),
        "unexpected stderr: {stderr}"
    );

    // The read-only plan must not create a commit.
    let head = Command::new("git")
        .args(["rev-parse", "--verify", "HEAD"])
        .current_dir(&repo.repo)
        .envs(repo.envs())
        .output()
        .unwrap();
    assert!(!head.status.success());
}

#[test]
fn lock_contention_is_reported_as_contention_not_an_os_error() {
    let repo = TestRepo::new("runner-lock");
    repo.write_config("[agents.fake]\nexecutable = \"git\"\nargs = []\n");
    repo.agentwt_ok(&["start", "task", "--no-launch", "--agent", "fake"]);

    // Hold the per-session lock exactly as a live runner would, then assert the
    // second runner reports contention instead of a raw OS error.
    // Take the exact lock path the store uses for this session.
    let id = repo.session_id("task");
    let dir = find_state_file(&repo.state)
        .parent()
        .expect("state dir")
        .join("sessions");
    fs::create_dir_all(&dir).expect("sessions dir");
    let lock_file = dir.join(format!("{id}.lock"));
    let file = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(&lock_file)
        .expect("open lock file");
    file.lock_exclusive().expect("take the session lock");

    // A command that must wait for the repository lock. On Windows a lock
    // conflict surfaces as `os error 33`, which is not `WouldBlock`, so it used
    // to abort immediately instead of waiting out the timeout.
    let output = repo.agentwt(&["list"]);
    let stderr = String::from_utf8_lossy(&output.stderr);
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        !stderr.contains("os error 33"),
        "leaked a raw file-lock error: stdout={stdout} stderr={stderr}"
    );

    drop(file);
}

#[test]
fn cleanup_names_the_next_step_when_an_agent_is_running() {
    let repo = TestRepo::new("cleanup-running");
    repo.write_config("[agents.fake]\nexecutable = \"git\"\nargs = []\n");
    repo.agentwt_ok(&["start", "task", "--no-launch", "--agent", "fake"]);

    let state_file = find_state_file(&repo.state);
    let mut value: serde_json::Value =
        serde_json::from_slice(&fs::read(&state_file).unwrap()).unwrap();
    let pid = std::process::id();
    let identity = agentwt::platform::process_identity(pid).unwrap();
    for session in value["sessions"].as_array_mut().unwrap() {
        session["runner_pid"] = serde_json::json!(pid);
        session["process_identity"] = serde_json::json!(identity);
        session["last_result"] = serde_json::json!("running");
    }
    fs::write(&state_file, serde_json::to_vec(&value).unwrap()).unwrap();

    let output = repo.agentwt(&["cleanup", "task", "--yes"]);
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("still running"),
        "expected a running-agent message: {stderr}"
    );
    assert!(
        stderr.contains("agentwt stop"),
        "expected a concrete next step: {stderr}"
    );
}

#[test]
fn discard_removes_a_dirty_unmerged_session_in_one_command() {
    let repo = TestRepo::new("cleanup-discard");
    repo.write_config("[agents.fake]\nexecutable = \"git\"\nargs = []\n");
    repo.agentwt_ok(&["start", "task", "--no-launch", "--agent", "fake"]);
    let path = repo.worktree_path("task");
    fs::write(path.join("scratch.txt"), "junk\n").unwrap();

    // Without authorisation the removal is refused with guidance.
    let output = repo.agentwt(&["cleanup", "task", "--yes"]);
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("--discard"),
        "expected --discard in the guidance: {stderr}"
    );

    // --discard authorizes everything at once.
    let output = repo.agentwt_ok(&["cleanup", "task", "--yes", "--discard"]);
    assert!(String::from_utf8_lossy(&output.stdout).contains("remove task"));
    assert!(!path.exists(), "worktree should be gone");
    assert!(
        !repo
            .git(&["branch", "--list", "agent/task"])
            .stdout
            .iter()
            .any(|b| *b != b'\n'),
        "branch should be deleted"
    );
    assert!(repo.list_json().as_array().unwrap().is_empty());
}

#[test]
fn discard_does_not_kill_anything_on_a_dry_run() {
    let repo = TestRepo::new("cleanup-discard-dry");
    repo.write_config("[agents.fake]\nexecutable = \"git\"\nargs = []\n");
    repo.agentwt_ok(&["start", "task", "--no-launch", "--agent", "fake"]);

    let output = repo.agentwt_ok(&["cleanup", "task", "--yes", "--discard", "--dry-run"]);
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("remove task"),
        "unexpected output: {stdout}"
    );
    assert!(
        repo.worktree_path("task").is_dir(),
        "dry run removed the worktree"
    );
}

#[test]
fn forget_explains_that_the_worktree_must_be_removed_first() {
    let repo = TestRepo::new("forget-live-worktree");
    repo.write_config("[agents.fake]\nexecutable = \"git\"\nargs = []\n");
    repo.agentwt_ok(&["start", "task", "--no-launch", "--agent", "fake"]);

    let output = repo.agentwt(&["forget", "task", "--yes"]);
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("worktree still exists"),
        "expected the real cause: {stderr}"
    );
    assert!(
        stderr.contains("--discard"),
        "expected an actionable next step: {stderr}"
    );
    // The record must survive a refused forget.
    assert_eq!(repo.list_json().as_array().unwrap().len(), 1);
}

#[test]
fn forget_succeeds_once_the_worktree_is_gone() {
    let repo = TestRepo::new("forget-stale-record");
    repo.write_config("[agents.fake]\nexecutable = \"git\"\nargs = []\n");
    repo.agentwt_ok(&["start", "task", "--no-launch", "--agent", "fake"]);
    let path = repo.worktree_path("task");

    // Remove the directory out from under agentwt, as a user might.
    fs::remove_dir_all(&path).unwrap();
    repo.agentwt_ok(&["forget", "task", "--yes"]);

    assert!(repo.list_json().as_array().unwrap().is_empty());
    // The branch is deliberately kept.
    let branches = repo.git(&["branch", "--list", "agent/task"]);
    assert!(
        String::from_utf8_lossy(&branches.stdout).contains("agent/task"),
        "forget must not delete the branch"
    );
}

#[test]
fn removal_survives_files_that_cannot_be_deleted() {
    let repo = TestRepo::new("cleanup-locked-file");
    repo.write_config("[agents.fake]\nexecutable = \"git\"\nargs = []\n");
    repo.agentwt_ok(&["start", "locked", "--no-launch", "--agent", "fake"]);
    let path = repo.worktree_path("locked");
    assert!(path.is_dir());

    // Make one entry undeletable the way Windows locking does. On Unix a
    // read-only directory is the portable equivalent: it blocks removal of the
    // directory itself while still allowing the parent to be enumerated.
    let blocker = path.join("blocked");
    fs::create_dir(&blocker).unwrap();
    fs::write(blocker.join("keep.txt"), "x").unwrap();
    let mut perms = fs::metadata(&blocker).unwrap().permissions();
    perms.set_readonly(true);
    fs::set_permissions(&blocker, perms.clone()).unwrap();

    // Whatever the platform decides to do, the command must either succeed
    // cleanly or fail with a message that names the process/handle problem —
    // never a bare "Git command failed" with no explanation.
    let output = repo.agentwt(&["cleanup", "locked", "--yes", "--discard"]);
    let stderr = String::from_utf8_lossy(&output.stderr);
    if !output.status.success() {
        assert!(
            stderr.contains("cannot delete") || stderr.contains("holding a file"),
            "expected an explained failure: {stderr}"
        );
    }

    // A failure must not leave a record pointing at a deleted directory.
    let listed = repo.list_json();
    let still_recorded = listed
        .as_array()
        .unwrap()
        .iter()
        .any(|item| item["name"] == "locked");
    if still_recorded {
        assert!(
            path.exists(),
            "a kept record must still have a directory behind it"
        );
    }

    // Clean up the blocker so the test repo can be dropped on Windows.
    #[allow(clippy::permissions_set_readonly_false)]
    perms.set_readonly(false);
    let _ = fs::set_permissions(&blocker, perms);
    let _ = fs::remove_dir_all(&path);
}

/// Pretend something is holding the worktree open, the way a terminal, editor,
/// or running agent does on Windows.
///
/// A read-only *directory* is not a reliable stand-in: `remove_dir_all_retrying`
/// clears the read-only bit on every entry, which correctly deletes it anyway.
/// A process with its working directory inside the tree is the real failure and
/// behaves the same on every platform, so it is what these tests use.
#[cfg(windows)]
struct OpenHandle {
    child: Option<Child>,
    /// The directory the holder's working directory is set to.
    blocker: PathBuf,
}

#[cfg(windows)]
impl OpenHandle {
    fn acquire(worktree: &Path) -> Self {
        let blocker = worktree.join("agentwt-holder");
        fs::create_dir_all(&blocker).unwrap();
        fs::write(blocker.join("held.txt"), "held\n").unwrap();
        // `git cat-file --batch` reads its commands from stdin and blocks
        // forever if nothing is written, which makes it a portable way to keep
        // a process alive with a working directory inside the worktree.
        let child = Command::new("git")
            .args(["cat-file", "--batch"])
            .current_dir(&blocker)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("git should be installed");
        // Give the child a moment to actually take the directory as its cwd.
        std::thread::sleep(std::time::Duration::from_millis(200));
        Self {
            child: Some(child),
            blocker,
        }
    }

    fn release(mut self) {
        self.stop();
    }

    fn stop(&mut self) {
        if let Some(mut child) = self.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
        let _ = fs::remove_dir_all(&self.blocker);
    }
}

#[cfg(windows)]
impl Drop for OpenHandle {
    fn drop(&mut self) {
        self.stop();
    }
}

#[cfg(windows)]
#[test]
fn open_handle_blocks_deletion_so_this_test_is_not_a_false_positive() {
    // Guard the premise: if a held directory were deletable, every test below
    // would pass for the wrong reason.
    let repo = TestRepo::new("open-handle-premise");
    repo.write_config("[agents.fake]\nexecutable = \"git\"\nargs = []\n");
    repo.agentwt_ok(&["start", "task", "--no-launch", "--agent", "fake"]);
    let path = repo.worktree_path("task");

    let handle = OpenHandle::acquire(&path);
    let deletion = fs::remove_dir_all(&path);
    assert!(
        deletion.is_err(),
        "the held directory was deleted, so the lock is not real"
    );
    handle.release();
    let _ = fs::remove_dir_all(&path);
}

#[cfg(windows)]
#[test]
fn a_failed_removal_keeps_state_consistent_and_recovers_in_one_command() {
    let repo = TestRepo::new("cleanup-leftover-recovery");
    repo.write_config("[agents.fake]\nexecutable = \"git\"\nargs = []\n");
    repo.agentwt_ok(&["start", "task", "--no-launch", "--agent", "fake"]);
    let path = repo.worktree_path("task");

    let handle = OpenHandle::acquire(&path);

    let output = repo.agentwt(&["cleanup", "task", "--yes", "--discard"]);
    assert!(
        !output.status.success(),
        "cleanup should have failed against a held directory"
    );
    let stderr = String::from_utf8_lossy(&output.stderr);

    // The message must name the cause, never a bare Git failure.
    assert!(
        stderr.contains("cannot delete"),
        "expected the real cause: {stderr}"
    );
    // ...with exactly one wrapper, not a doubled one.
    assert_eq!(
        stderr.matches("safety check failed").count(),
        1,
        "doubled error prefix: {stderr}"
    );
    // ...and the next step.
    assert!(
        stderr.contains("reconcile"),
        "expected an actionable next step: {stderr}"
    );

    // A refused removal must leave a consistent state: the record survives and
    // it still points at a directory that really exists.
    assert!(
        repo.list_json()
            .as_array()
            .unwrap()
            .iter()
            .any(|item| item["name"] == "task"),
        "the record must survive a failed removal"
    );
    assert!(path.is_dir(), "the record must not point at nothing");

    // Release the holder, then a single command finishes the job.
    handle.release();
    let output = repo.agentwt_ok(&["reconcile", "--yes"]);
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("deleted leftover directory"),
        "expected the retry to finish the deletion: {stdout}"
    );
    assert!(
        stdout.contains("dropped session task"),
        "expected the record to follow the directory: {stdout}"
    );
    assert!(!path.exists(), "the leftover directory should be gone");
    assert!(
        repo.list_json().as_array().unwrap().is_empty(),
        "no record may survive once its directory is deleted"
    );
}

#[cfg(windows)]
#[test]
fn reconcile_keeps_the_record_when_the_leftover_is_still_held() {
    let repo = TestRepo::new("cleanup-leftover-still-held");
    repo.write_config("[agents.fake]\nexecutable = \"git\"\nargs = []\n");
    repo.agentwt_ok(&["start", "task", "--no-launch", "--agent", "fake"]);
    let path = repo.worktree_path("task");

    let handle = OpenHandle::acquire(&path);
    assert!(
        !repo
            .agentwt(&["cleanup", "task", "--yes", "--discard"])
            .status
            .success()
    );

    // Still held, so the retry must not claim success or drop the record.
    let output = repo.agentwt_ok(&["reconcile", "--yes"]);
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("still in use"),
        "expected the retry to report the surviving lock: {stdout}"
    );
    assert!(
        repo.list_json()
            .as_array()
            .unwrap()
            .iter()
            .any(|item| item["name"] == "task"),
        "a surviving directory must keep its record"
    );
    assert!(path.is_dir(), "the directory must still be there");
    handle.release();
}

#[cfg(windows)]
#[test]
fn a_batch_cleanup_skips_a_held_worktree_and_finishes_the_rest() {
    let repo = TestRepo::new("cleanup-merged-skips");
    repo.write_config("[agents.fake]\nexecutable = \"git\"\nargs = []\n");
    repo.agentwt_ok(&["start", "alpha", "--no-launch", "--agent", "fake"]);
    repo.agentwt_ok(&["start", "beta", "--no-launch", "--agent", "fake"]);
    let alpha = repo.worktree_path("alpha");
    let beta = repo.worktree_path("beta");

    let handle = OpenHandle::acquire(&alpha);
    let output = repo.agentwt_ok(&[
        "cleanup",
        "--merged",
        "--yes",
        "--force-unmerged",
        "--force-dirty",
    ]);
    let stdout = String::from_utf8_lossy(&output.stdout);

    // The batch must not abort on the first undeletable worktree.
    assert!(
        !beta.exists(),
        "the batch must keep going past a failure: {stdout}"
    );
    assert!(alpha.exists(), "the held worktree cannot have vanished");
    assert!(
        stdout.contains("skipped alpha"),
        "expected an explicit skip: {stdout}"
    );

    // The skip path must still record the leftover so reconcile can retry.
    handle.release();
    let output = repo.agentwt_ok(&["reconcile", "--yes"]);
    let recovered = String::from_utf8_lossy(&output.stdout);
    assert!(
        recovered.contains("deleted leftover directory"),
        "a skipped worktree must still be retried later: {recovered}"
    );
    assert!(!alpha.exists(), "the retry should delete it");
}

#[cfg(windows)]
#[test]
fn reconcile_dry_run_never_deletes_a_leftover() {
    let repo = TestRepo::new("cleanup-leftover-dry");
    repo.write_config("[agents.fake]\nexecutable = \"git\"\nargs = []\n");
    repo.agentwt_ok(&["start", "task", "--no-launch", "--agent", "fake"]);
    let path = repo.worktree_path("task");

    let handle = OpenHandle::acquire(&path);
    assert!(
        !repo
            .agentwt(&["cleanup", "task", "--yes", "--discard"])
            .status
            .success()
    );

    // The holder is gone but the sweep has not run yet.
    handle.release();
    let output = repo.agentwt_ok(&["reconcile", "--dry-run"]);
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("would delete leftover"),
        "expected a dry run preview: {stdout}"
    );
    assert!(path.is_dir(), "a dry run must not delete anything");
}

#[cfg(windows)]
#[test]
fn a_leftover_retry_leaves_no_empty_container_behind() {
    let repo = TestRepo::new("cleanup-leftover-container");
    repo.write_config("[agents.fake]\nexecutable = \"git\"\nargs = []\n");
    repo.agentwt_ok(&["start", "task", "--no-launch", "--agent", "fake"]);
    let path = repo.worktree_path("task");
    let container = path.parent().unwrap().to_owned();
    assert!(container.is_dir());

    let handle = OpenHandle::acquire(&path);
    assert!(
        !repo
            .agentwt(&["cleanup", "task", "--yes", "--discard"])
            .status
            .success()
    );
    handle.release();

    repo.agentwt_ok(&["reconcile", "--yes"]);
    assert!(!path.exists());
    assert!(
        !container.exists(),
        "an emptied container should be removed like cleanup does"
    );
}

/// Make the state claim a runner that is not running, the way closing an
/// agent's terminal leaves it: the supervisor was killed, so the pid is gone
/// and `last_result` was never updated.
fn fake_finished_runner(repo: &TestRepo) {
    let state_file = find_state_file(&repo.state);
    let mut value: serde_json::Value =
        serde_json::from_slice(&fs::read(&state_file).unwrap()).unwrap();
    // A pid that is not alive, with the identity that was recorded for it.
    value["sessions"][0]["runner_pid"] = serde_json::json!(u32::MAX - 1);
    value["sessions"][0]["process_identity"] = serde_json::json!(12345);
    value["sessions"][0]["last_result"] = serde_json::json!("running");
    fs::write(&state_file, serde_json::to_vec_pretty(&value).unwrap()).unwrap();
}

#[test]
fn a_closed_agent_terminal_clears_the_session_without_reconcile() {
    let repo = TestRepo::new("agent-closed-no-reconcile");
    repo.write_config("[agents.fake]\nexecutable = \"git\"\nargs = []\n");
    repo.agentwt_ok(&["start", "task", "--no-launch", "--agent", "fake"]);
    fake_finished_runner(&repo);

    // Before any refresh the record still says running, which is the state the
    // user sees right after closing the window.
    let state_file = find_state_file(&repo.state);
    let raw: serde_json::Value = serde_json::from_slice(&fs::read(&state_file).unwrap()).unwrap();
    assert_eq!(raw["sessions"][0]["last_result"], "running");

    // A plain dashboard refresh must clear it: no `reconcile`, no extra flags.
    let rows = repo.list_json();
    assert_ne!(
        rows[0]["agent_status"], "running",
        "a finished agent must not still read as running: {rows}"
    );

    // ...and the fix is persisted, so the next reader sees it too.
    let saved: serde_json::Value = serde_json::from_slice(&fs::read(&state_file).unwrap()).unwrap();
    assert_eq!(saved["sessions"][0]["runner_pid"], serde_json::Value::Null);
    assert_ne!(saved["sessions"][0]["last_result"], "running");

    repo.agentwt_ok(&["cleanup", "task", "-U", "-y"]);
}

#[test]
fn the_web_snapshot_clears_a_closed_agent_too() {
    let repo = TestRepo::new("agent-closed-web");
    repo.write_config("[agents.fake]\nexecutable = \"git\"\nargs = []\n");
    repo.agentwt_ok(&["start", "task", "--no-launch", "--agent", "fake"]);
    fake_finished_runner(&repo);

    let server = start_server(&repo);
    let (status, body) = http_request(
        server.port,
        "GET",
        "/api/snapshot",
        Some("test-token"),
        None,
    );
    assert_eq!(status, 200);
    assert!(
        !body.contains("\"agent_status\": \"running\""),
        "the web dashboard must not show a closed agent as running: {body}"
    );
    drop(server);

    repo.agentwt_ok(&["cleanup", "task", "-U", "-y"]);
}

#[test]
fn stop_clears_a_finished_agent_instead_of_erroring() {
    let repo = TestRepo::new("agent-stop-closed");
    repo.write_config("[agents.fake]\nexecutable = \"git\"\nargs = []\n");
    repo.agentwt_ok(&["start", "task", "--no-launch", "--agent", "fake"]);
    fake_finished_runner(&repo);

    // Pressing stop on an agent whose terminal is already gone should settle
    // the record, not refuse because there is nothing to signal.
    let output = repo.agentwt_ok(&["stop", "task"]);
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("already exited") || stdout.contains("cleared"),
        "expected an explanatory message: {stdout}"
    );
    let rows = repo.list_json();
    assert_ne!(rows[0]["agent_status"], "running");

    repo.agentwt_ok(&["cleanup", "task", "-U", "-y"]);
}

#[test]
fn a_running_agent_is_never_reaped() {
    let repo = TestRepo::new("agent-live-kept");
    repo.write_config("[agents.fake]\nexecutable = \"git\"\nargs = []\n");
    repo.agentwt_ok(&["start", "task", "--no-launch", "--agent", "fake"]);

    // Record this test process as the runner: it is unquestionably alive, and
    // `agentwt snapshot` refuses to touch a pid whose identity still matches.
    let state_file = find_state_file(&repo.state);
    let mut value: serde_json::Value =
        serde_json::from_slice(&fs::read(&state_file).unwrap()).unwrap();
    // A live pid with a *different* identity is a reused pid, which is also
    // never cleared automatically; either way the status must stay put.
    value["sessions"][0]["runner_pid"] = serde_json::json!(std::process::id());
    value["sessions"][0]["process_identity"] = serde_json::json!(0);
    value["sessions"][0]["last_result"] = serde_json::json!("running");
    fs::write(&state_file, serde_json::to_vec_pretty(&value).unwrap()).unwrap();

    let rows = repo.list_json();
    assert_eq!(
        rows[0]["agent_status"], "stale-runner",
        "a live pid must not be reaped as finished: {rows}"
    );

    // Leave the record consistent so cleanup is not blocked by it.
    let mut value: serde_json::Value =
        serde_json::from_slice(&fs::read(&state_file).unwrap()).unwrap();
    value["sessions"][0]["runner_pid"] = serde_json::Value::Null;
    value["sessions"][0]["process_identity"] = serde_json::Value::Null;
    value["sessions"][0]["last_result"] = serde_json::json!("exited");
    fs::write(&state_file, serde_json::to_vec_pretty(&value).unwrap()).unwrap();
    repo.agentwt_ok(&["cleanup", "task", "-U", "-y"]);
}

#[test]
fn serve_status_recovers_the_token_and_drops_stale_records() {
    let repo = TestRepo::new("serve-status");
    repo.write_config("[agents.fake]\nexecutable = \"git\"\nargs = []\n");

    // Nothing has been served yet.
    let output = repo.agentwt_ok(&["serve", "--status"]);
    assert!(
        String::from_utf8_lossy(&output.stdout).contains("no running agentwt server"),
        "expected an empty status: {}",
        String::from_utf8_lossy(&output.stdout)
    );

    // A session has to exist before the state directory is on disk.
    repo.agentwt_ok(&["start", "task", "--no-launch", "--agent", "fake"]);

    let state_dir = find_state_file(&repo.state)
        .parent()
        .expect("state dir")
        .to_owned();
    // A record left by a server that has exited must not send the user to a
    // dead port, and must be cleaned up.
    let dead = state_dir.join("serve-7878.json");
    fs::write(
        &dead,
        r#"{"pid":4294967295,"port":7878,"host":"127.0.0.1","token":"dead","url":"http://127.0.0.1:7878/?token=dead"}"#,
    )
    .unwrap();
    let output = repo.agentwt_ok(&["serve", "--status"]);
    assert!(
        String::from_utf8_lossy(&output.stdout).contains("no running agentwt server"),
        "a dead server must not be reported"
    );
    assert!(!dead.exists(), "a stale record must be removed");

    // A record whose process is alive is reported with its full URL, which is
    // how a lost token is recovered without restarting the server.
    let live = state_dir.join("serve-7879.json");
    let me = std::process::id();
    fs::write(
        &live,
        format!(
            r#"{{"pid":{me},"port":7879,"host":"127.0.0.1","token":"livetok","url":"http://127.0.0.1:7879/?token=livetok"}}"#
        ),
    )
    .unwrap();
    let output = repo.agentwt_ok(&["serve", "--status"]);
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("http://127.0.0.1:7879/?token=livetok"),
        "expected the live URL: {stdout}"
    );
    assert!(live.exists(), "a live record must be kept");
}

#[test]
fn serve_status_works_outside_a_repository() {
    let repo = TestRepo::new("serve-status-outside");
    repo.write_config("[agents.fake]\nexecutable = \"git\"\nargs = []\n");
    repo.agentwt_ok(&["start", "task", "--no-launch", "--agent", "fake"]);

    // The whole point of `--status` is recovering a token later, possibly from
    // a directory that is not a repository. It must not fail discovery.
    let outside = repo.root.join("outside");
    fs::create_dir_all(&outside).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_agentwt"))
        .args(["serve", "--status"])
        .current_dir(&outside)
        .envs(repo.envs())
        .output()
        .expect("agentwt binary should run");
    assert!(
        output.status.success(),
        "serve --status failed outside a repo: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("no running agentwt server"),
        "expected a status line, got: {stdout}"
    );
    assert!(
        !stdout.contains("not inside a Git repository"),
        "status must not require a repository: {stdout}"
    );
}

#[test]
fn init_writes_configuration_without_requiring_confirmation() {
    let repo = TestRepo::new("init-writes");
    let config = repo.repo.join(".agentwt.toml");
    assert!(!config.exists());

    // `init` only creates a file that does not exist, so it must not demand
    // --yes the way destructive commands do.
    let output = repo.agentwt_ok(&["init"]);
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("wrote:"), "expected a write: {stdout}");
    assert!(config.exists(), "init should have written the config");
    let body = fs::read_to_string(&config).unwrap();
    assert!(body.contains("branch_prefix"), "{body}");
}

#[test]
fn init_does_not_overwrite_an_existing_configuration() {
    let repo = TestRepo::new("init-no-overwrite");
    let config = repo.repo.join(".agentwt.toml");
    fs::write(&config, "# hand written\n").unwrap();

    let output = repo.agentwt_ok(&["init"]);
    assert!(
        String::from_utf8_lossy(&output.stdout).contains("already exists"),
        "expected an idempotent message: {}",
        String::from_utf8_lossy(&output.stdout)
    );
    assert_eq!(
        fs::read_to_string(&config).unwrap(),
        "# hand written\n",
        "init must never overwrite an existing configuration"
    );
}

#[test]
fn init_outside_a_repository_names_the_next_step() {
    let repo = TestRepo::new("init-outside");
    let outside = repo.root.join("outside");
    fs::create_dir_all(&outside).unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_agentwt"))
        .args(["init"])
        .current_dir(&outside)
        .envs(repo.envs())
        .output()
        .expect("agentwt binary should run");
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("not inside a Git repository"),
        "expected the cause: {stderr}"
    );
    assert!(
        stderr.contains("git init"),
        "expected the next step: {stderr}"
    );
}
