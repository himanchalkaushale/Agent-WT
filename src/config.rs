use std::{
    collections::BTreeMap,
    env, fs,
    path::{Component, Path, PathBuf},
};

use serde::{Deserialize, Serialize};

use crate::{Error, Result};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub branch_prefix: String,
    pub default_agent: String,
    pub default_remote: String,
    pub terminal: TerminalConfig,
    pub agents: BTreeMap<String, AgentConfig>,
    pub platform: PlatformConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct TerminalConfig {
    pub kind: String,
    pub hold_on_exit: bool,
    pub custom: Option<CustomTerminal>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CustomTerminal {
    pub executable: String,
    pub args: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AgentConfig {
    /// Command to run. May be a bare name resolved on PATH or a path.
    pub executable: String,
    /// Arguments passed before any arguments forwarded by the user.
    pub args: Vec<String>,
    /// Environment variables applied to the agent process.
    pub env: BTreeMap<String, String>,
    /// Optional working directory relative to the worktree root.
    pub workdir: Option<String>,
    /// Lower numbers are preferred by automatic detection.
    pub priority: u32,
    /// Alternative names accepted by `--agent`.
    pub aliases: Vec<String>,
    /// Additional executable names to try when `executable` is not found.
    pub detect: Vec<String>,
    pub platform: AgentPlatforms,
}

impl Default for AgentConfig {
    fn default() -> Self {
        Self {
            executable: String::new(),
            args: Vec::new(),
            env: BTreeMap::new(),
            workdir: None,
            priority: 100,
            aliases: Vec::new(),
            detect: Vec::new(),
            platform: AgentPlatforms::default(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct AgentPlatforms {
    pub linux: Option<AgentOverride>,
    pub windows: Option<AgentOverride>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentOverride {
    pub executable: String,
    #[serde(default)]
    pub args: Option<Vec<String>>,
    #[serde(default)]
    pub env: Option<BTreeMap<String, String>>,
    #[serde(default)]
    pub workdir: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct PlatformConfig {
    pub linux: PlatformOverride,
    pub windows: PlatformOverride,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct PlatformOverride {
    pub worktree_root: String,
}

/// A fully resolved agent adapter for the current platform.
#[derive(Debug, Clone)]
pub struct AgentSpec {
    pub name: String,
    pub executable: String,
    pub args: Vec<String>,
    pub env: BTreeMap<String, String>,
    pub workdir: Option<String>,
    pub detect: Vec<String>,
    pub priority: u32,
    pub aliases: Vec<String>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            branch_prefix: "agent/".into(),
            default_agent: "auto".into(),
            default_remote: "origin".into(),
            terminal: TerminalConfig::default(),
            agents: builtin_agents(),
            platform: PlatformConfig::default(),
        }
    }
}

/// Built-in adapters for common CLI coding agents.
///
/// These are only defaults: any of them can be overridden, and any other CLI
/// agent can be added under `[agents.<name>]` in configuration.
fn builtin_agents() -> BTreeMap<String, AgentConfig> {
    let mut agents = BTreeMap::new();
    let mut add =
        |name: &str, executable: &str, priority: u32, aliases: &[&str], detect: &[&str]| {
            agents.insert(
                name.to_owned(),
                AgentConfig {
                    executable: executable.to_owned(),
                    priority,
                    aliases: aliases.iter().map(|value| (*value).to_owned()).collect(),
                    detect: detect.iter().map(|value| (*value).to_owned()).collect(),
                    ..Default::default()
                },
            );
        };

    add(
        "pi",
        "pi",
        5,
        &["pi-agent", "pi-coding-agent", "earendil-pi"],
        &["pi"],
    );
    add(
        "codex",
        "codex",
        10,
        &["openai-codex"],
        &["codex", "openai-codex"],
    );
    add(
        "claude",
        "claude",
        20,
        &["claude-code", "anthropic-claude"],
        &["claude", "claude-code"],
    );
    add("aider", "aider", 30, &[], &["aider", "aider-chat"]);
    add(
        "cursor-agent",
        "cursor-agent",
        40,
        &["cursor"],
        &["cursor-agent"],
    );
    add(
        "gemini",
        "gemini",
        50,
        &["gemini-cli"],
        &["gemini", "gemini-cli"],
    );
    add("opencode", "opencode", 60, &[], &["opencode"]);
    add("goose", "goose", 70, &[], &["goose"]);
    add("amp", "amp", 80, &[], &["amp"]);
    add(
        "copilot",
        "copilot",
        90,
        &["github-copilot"],
        &["copilot", "github-copilot"],
    );
    add("qwen", "qwen", 100, &["qwen-code"], &["qwen", "qwen-code"]);
    add("crush", "crush", 110, &[], &["crush"]);
    add("droid", "droid", 120, &[], &["droid"]);
    add("openhands", "openhands", 130, &[], &["openhands"]);
    add("gptme", "gptme", 140, &[], &["gptme"]);
    add("aichat", "aichat", 150, &[], &["aichat"]);
    add("mods", "mods", 160, &[], &["mods"]);
    add("sgpt", "sgpt", 170, &["shell-gpt"], &["sgpt", "shell-gpt"]);
    add("llm", "llm", 180, &[], &["llm"]);
    add("fabric", "fabric", 190, &[], &["fabric"]);
    add(
        "open-interpreter",
        "open-interpreter",
        200,
        &["interpreter"],
        &["open-interpreter", "interpreter"],
    );

    agents
}

impl Default for TerminalConfig {
    fn default() -> Self {
        Self {
            kind: "auto".into(),
            hold_on_exit: false,
            custom: None,
        }
    }
}
impl Default for PlatformOverride {
    fn default() -> Self {
        Self {
            worktree_root: "../.${repo_name}.agentwt".into(),
        }
    }
}

impl Config {
    pub fn load(main_root: &Path) -> Result<Self> {
        let defaults =
            toml::Value::try_from(Self::default()).map_err(|e| Error::Config(e.to_string()))?;
        let mut merged = defaults;
        if let Some(path) = user_config_path() {
            merge_file(&mut merged, &path)?;
        }
        merge_file(&mut merged, &main_root.join(".agentwt.toml"))?;
        let config: Self = merged.try_into()?;
        config.validate()?;
        Ok(config)
    }

    pub fn validate(&self) -> Result<()> {
        if self.branch_prefix.is_empty()
            || self.branch_prefix.starts_with('-')
            || self.branch_prefix.contains("..")
        {
            return Err(Error::Config(
                "branch_prefix is not a safe Git ref prefix".into(),
            ));
        }
        if !["auto", "konsole", "windows-terminal", "custom", "none"]
            .contains(&self.terminal.kind.as_str())
        {
            return Err(Error::Config(format!(
                "unknown terminal kind `{}`",
                self.terminal.kind
            )));
        }
        if self.terminal.kind == "custom" && self.terminal.custom.is_none() {
            return Err(Error::Config(
                "terminal.kind=custom requires terminal.custom".into(),
            ));
        }
        if self.default_agent != "auto" && self.resolve_agent_name(&self.default_agent).is_none() {
            return Err(Error::Config(format!(
                "default_agent references unknown adapter `{}`",
                self.default_agent
            )));
        }

        let mut seen_aliases: Vec<String> = Vec::new();
        for (name, agent) in &self.agents {
            if name.trim().is_empty() {
                return Err(Error::Config("agent name cannot be empty".into()));
            }
            if agent.executable.trim().is_empty() {
                return Err(Error::Config(format!(
                    "agent `{name}` has an empty executable"
                )));
            }
            if let Some(workdir) = &agent.workdir {
                validate_workdir(workdir)
                    .map_err(|message| Error::Config(format!("agent `{name}`: {message}")))?;
            }
            for alias in &agent.aliases {
                if alias.trim().is_empty() {
                    return Err(Error::Config(format!("agent `{name}` has an empty alias")));
                }
                if same_agent_name(alias, name) {
                    return Err(Error::Config(format!(
                        "agent `{name}` has an alias equal to its own name"
                    )));
                }
                if seen_aliases
                    .iter()
                    .any(|value| same_agent_name(value, alias))
                {
                    return Err(Error::Config(format!(
                        "agent alias `{alias}` is defined more than once"
                    )));
                }
                seen_aliases.push(alias.clone());
            }
            for key in agent.env.keys() {
                if key.trim().is_empty() {
                    return Err(Error::Config(format!(
                        "agent `{name}` has an empty environment variable name"
                    )));
                }
            }
            for candidate in &agent.detect {
                if candidate.trim().is_empty() {
                    return Err(Error::Config(format!(
                        "agent `{name}` has an empty detect candidate"
                    )));
                }
            }
            for (platform, override_) in [
                ("linux", agent.platform.linux.as_ref()),
                ("windows", agent.platform.windows.as_ref()),
            ] {
                if let Some(override_) = override_ {
                    if override_.executable.trim().is_empty() {
                        return Err(Error::Config(format!(
                            "agent `{name}` has an empty {platform} executable"
                        )));
                    }
                    if let Some(workdir) = &override_.workdir {
                        validate_workdir(workdir).map_err(|message| {
                            Error::Config(format!("agent `{name}` ({platform}): {message}"))
                        })?;
                    }
                    if let Some(env) = &override_.env {
                        for key in env.keys() {
                            if key.trim().is_empty() {
                                return Err(Error::Config(format!(
                                    "agent `{name}` ({platform}) has an empty environment variable name"
                                )));
                            }
                        }
                    }
                }
            }
        }
        Ok(())
    }

    pub fn worktree_pattern(&self) -> &str {
        if cfg!(windows) {
            &self.platform.windows.worktree_root
        } else {
            &self.platform.linux.worktree_root
        }
    }

    /// Resolves a configured agent name or alias to its canonical key.
    pub fn resolve_agent_name(&self, name: &str) -> Option<String> {
        if self.agents.contains_key(name) {
            return Some(name.to_owned());
        }
        self.agents.iter().find_map(|(key, agent)| {
            agent
                .aliases
                .iter()
                .any(|alias| same_agent_name(alias, name))
                .then(|| key.clone())
        })
    }

    /// Resolves an agent name or alias into a platform-specific adapter.
    pub fn agent(&self, name: &str) -> Result<AgentSpec> {
        let key = self
            .resolve_agent_name(name)
            .ok_or_else(|| Error::Config(format!("unknown agent adapter `{name}`")))?;
        let agent = &self.agents[&key];
        let override_ = if cfg!(windows) {
            agent.platform.windows.as_ref()
        } else {
            agent.platform.linux.as_ref()
        };
        let executable = override_
            .map(|value| value.executable.clone())
            .unwrap_or_else(|| agent.executable.clone());
        let args = override_
            .and_then(|value| value.args.clone())
            .unwrap_or_else(|| agent.args.clone());
        let env = override_
            .and_then(|value| value.env.clone())
            .unwrap_or_else(|| agent.env.clone());
        let workdir = override_
            .and_then(|value| value.workdir.clone())
            .or_else(|| agent.workdir.clone());
        Ok(AgentSpec {
            name: key,
            executable,
            args,
            env,
            workdir,
            detect: agent.detect.clone(),
            priority: agent.priority,
            aliases: agent.aliases.clone(),
        })
    }
}

fn same_agent_name(a: &str, b: &str) -> bool {
    if cfg!(windows) {
        a.eq_ignore_ascii_case(b)
    } else {
        a == b
    }
}

fn validate_workdir(workdir: &str) -> std::result::Result<(), String> {
    let path = Path::new(workdir);
    if path.is_absolute()
        || path.components().any(|component| {
            matches!(
                component,
                Component::ParentDir | Component::RootDir | Component::Prefix(_)
            )
        })
    {
        return Err(format!(
            "workdir must be a relative path inside the worktree: {workdir}"
        ));
    }
    Ok(())
}

fn merge_file(target: &mut toml::Value, path: &Path) -> Result<()> {
    if !path.exists() {
        return Ok(());
    }
    let input = fs::read_to_string(path)?;
    let value: toml::Value = toml::from_str(&input)?;
    merge(target, value);
    Ok(())
}

fn merge(target: &mut toml::Value, source: toml::Value) {
    match (target, source) {
        (toml::Value::Table(a), toml::Value::Table(b)) => {
            for (k, v) in b {
                merge(
                    a.entry(k).or_insert(toml::Value::Table(Default::default())),
                    v,
                );
            }
        }
        (a, b) => *a = b,
    }
}

pub fn user_config_path() -> Option<PathBuf> {
    if cfg!(windows) {
        env::var_os("APPDATA").map(|p| PathBuf::from(p).join("agentwt/config.toml"))
    } else {
        env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| env::var_os("HOME").map(|p| PathBuf::from(p).join(".config")))
            .map(|p| p.join("agentwt/config.toml"))
    }
}

pub fn state_root() -> Result<PathBuf> {
    let base = if cfg!(windows) {
        env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .map(|p| p.join("agentwt/state"))
    } else {
        env::var_os("XDG_STATE_HOME")
            .map(PathBuf::from)
            .or_else(|| env::var_os("HOME").map(|p| PathBuf::from(p).join(".local/state")))
            .map(|p| p.join("agentwt"))
    };
    base.ok_or_else(|| Error::Config("cannot determine user state directory".into()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn built_in_agents_include_common_adapters() {
        let config = Config::default();
        assert_eq!(config.default_agent, "auto");
        assert_eq!(config.agent("pi").unwrap().executable, "pi");
        assert_eq!(config.agent("claude").unwrap().executable, "claude");
        assert_eq!(config.agent("codex").unwrap().executable, "codex");
        assert_eq!(config.agent("aider").unwrap().executable, "aider");
        assert_eq!(
            config.agent("cursor-agent").unwrap().executable,
            "cursor-agent"
        );
    }

    #[test]
    fn aliases_resolve_to_canonical_names() {
        let config = Config::default();
        assert_eq!(config.agent("pi-agent").unwrap().name, "pi");
        assert_eq!(config.agent("cursor").unwrap().name, "cursor-agent");
        assert_eq!(config.agent("claude-code").unwrap().name, "claude");
        assert_eq!(config.agent("shell-gpt").unwrap().name, "sgpt");
    }

    #[test]
    fn custom_agents_are_fully_configurable() {
        let mut config = Config::default();
        config.agents.insert(
            "my-agent".into(),
            AgentConfig {
                executable: "my-agent".into(),
                args: vec!["--flag".into()],
                env: BTreeMap::from([("MY_MODEL".into(), "fast".into())]),
                workdir: Some("packages/app".into()),
                priority: 5,
                aliases: vec!["mine".into()],
                detect: vec!["my-agent".into(), "my-agent-cli".into()],
                ..Default::default()
            },
        );
        config.validate().unwrap();
        let spec = config.agent("mine").unwrap();
        assert_eq!(spec.name, "my-agent");
        assert_eq!(spec.args, vec!["--flag"]);
        assert_eq!(spec.env["MY_MODEL"], "fast");
        assert_eq!(spec.workdir.as_deref(), Some("packages/app"));
        assert_eq!(spec.priority, 5);
    }

    #[test]
    fn unsafe_workdir_is_rejected() {
        let mut config = Config::default();
        config.agents.insert(
            "bad".into(),
            AgentConfig {
                executable: "bad".into(),
                workdir: Some("../outside".into()),
                ..Default::default()
            },
        );
        assert!(config.validate().is_err());
    }

    #[test]
    fn duplicate_aliases_are_rejected() {
        let mut config = Config::default();
        config.agents.insert(
            "one".into(),
            AgentConfig {
                executable: "one".into(),
                aliases: vec!["shared".into()],
                ..Default::default()
            },
        );
        config.agents.insert(
            "two".into(),
            AgentConfig {
                executable: "two".into(),
                aliases: vec!["shared".into()],
                ..Default::default()
            },
        );
        assert!(config.validate().is_err());
    }

    #[test]
    fn explicit_names_shadow_builtin_aliases() {
        let mut config = Config::default();
        config.agents.insert(
            "cursor".into(),
            AgentConfig {
                executable: "cursor".into(),
                ..Default::default()
            },
        );
        config.validate().unwrap();
        assert_eq!(config.agent("cursor").unwrap().name, "cursor");
    }

    #[test]
    fn built_in_priorities_are_unique_and_ordered() {
        let config = Config::default();
        let mut priorities: Vec<u32> = config.agents.values().map(|agent| agent.priority).collect();
        priorities.sort_unstable();
        priorities.dedup();
        assert_eq!(priorities.len(), config.agents.len());
        assert_eq!(config.agent("pi").unwrap().priority, 5);
        assert_eq!(config.agent("codex").unwrap().priority, 10);
        assert!(config.agent("claude").unwrap().priority > 10);
    }
}
