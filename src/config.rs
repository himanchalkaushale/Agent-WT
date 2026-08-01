use std::{
    collections::BTreeMap,
    env, fs,
    path::{Path, PathBuf},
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

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct AgentConfig {
    pub executable: String,
    pub args: Vec<String>,
    pub platform: AgentPlatforms,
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

impl Default for Config {
    fn default() -> Self {
        let mut agents = BTreeMap::new();
        agents.insert(
            "claude".into(),
            AgentConfig {
                executable: "claude".into(),
                ..Default::default()
            },
        );
        agents.insert(
            "codex".into(),
            AgentConfig {
                executable: "codex".into(),
                ..Default::default()
            },
        );
        Self {
            branch_prefix: "agent/".into(),
            default_agent: "auto".into(),
            default_remote: "origin".into(),
            terminal: TerminalConfig::default(),
            agents,
            platform: PlatformConfig::default(),
        }
    }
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
        if self.default_agent != "auto" && !self.agents.contains_key(&self.default_agent) {
            return Err(Error::Config(format!(
                "default_agent references unknown adapter `{}`",
                self.default_agent
            )));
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

    pub fn agent(&self, name: &str) -> Result<(String, Vec<String>)> {
        let a = self
            .agents
            .get(name)
            .ok_or_else(|| Error::Config(format!("unknown agent adapter `{name}`")))?;
        let override_ = if cfg!(windows) {
            a.platform.windows.as_ref()
        } else {
            a.platform.linux.as_ref()
        };
        Ok(match override_ {
            Some(o) => (
                o.executable.clone(),
                o.args.clone().unwrap_or_else(|| a.args.clone()),
            ),
            None => (a.executable.clone(), a.args.clone()),
        })
    }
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
    fn built_in_agents_include_claude_and_codex() {
        let config = Config::default();
        assert_eq!(config.default_agent, "auto");
        assert_eq!(config.agent("claude").unwrap().0, "claude");
        assert_eq!(config.agent("codex").unwrap().0, "codex");
    }
}
