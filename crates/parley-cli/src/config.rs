use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::path::PathBuf;

pub const DEFAULT_SERVER_URL: &str = "https://parley.hamzaalsarakbi.com";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum BindingAdapter {
    Bb {
        thread_id: String,
    },
    T3code {
        thread_id: String,
        #[serde(default)]
        rpc_url: Option<String>,
    },
    Cmd {
        executable: String,
        #[serde(default)]
        args: Vec<String>,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CliConfig {
    #[serde(default = "default_url")]
    pub server_url: String,
    #[serde(default)]
    pub token: Option<String>,
    #[serde(default)]
    pub bindings: BTreeMap<String, BindingAdapter>,
}

fn default_url() -> String {
    DEFAULT_SERVER_URL.to_string()
}

impl Default for CliConfig {
    fn default() -> Self {
        Self {
            server_url: default_url(),
            token: None,
            bindings: BTreeMap::new(),
        }
    }
}

impl CliConfig {
    pub fn path() -> Result<PathBuf> {
        let base = dirs::config_dir()
            .ok_or_else(|| anyhow::anyhow!("Could not determine config directory"))?;
        Ok(base.join("parley").join("config.toml"))
    }

    pub fn load() -> Result<Self> {
        let path = Self::path()?;
        let mut cfg = if path.exists() {
            let raw =
                fs::read_to_string(&path).with_context(|| format!("reading {}", path.display()))?;
            toml::from_str::<CliConfig>(&raw)
                .with_context(|| format!("parsing {}", path.display()))?
        } else {
            CliConfig::default()
        };
        if let Ok(url) = std::env::var("PARLEY_URL")
            && !url.trim().is_empty()
        {
            cfg.server_url = url.trim().to_string();
        }
        if let Ok(tok) = std::env::var("PARLEY_TOKEN")
            && !tok.trim().is_empty()
        {
            cfg.token = Some(tok.trim().to_string());
        }
        Ok(cfg)
    }

    pub fn save(&self) -> Result<()> {
        let path = Self::path()?;
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let encoded = toml::to_string_pretty(self)?;
        fs::write(&path, encoded)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&path, fs::Permissions::from_mode(0o600))?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct WatchState {
    pub last_event_id: i64,
    pub dispatched_keys: HashSet<String>,
}

impl WatchState {
    pub fn path() -> Result<PathBuf> {
        let base = dirs::state_dir()
            .or_else(dirs::data_local_dir)
            .ok_or_else(|| anyhow::anyhow!("Could not determine local state directory"))?;
        Ok(base.join("parley").join("watch-state.json"))
    }

    pub fn load() -> Self {
        let Ok(path) = Self::path() else {
            return Self::default();
        };
        let Ok(raw) = fs::read_to_string(&path) else {
            return Self::default();
        };
        serde_json::from_str(&raw).unwrap_or_default()
    }

    pub fn save(&self) -> Result<()> {
        let path = Self::path()?;
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let mut trimmed = self.clone();
        if trimmed.dispatched_keys.len() > 2000 {
            let keep: HashSet<String> = trimmed.dispatched_keys.into_iter().take(1000).collect();
            trimmed.dispatched_keys = keep;
        }
        fs::write(&path, serde_json::to_string_pretty(&trimmed)?)?;
        Ok(())
    }
}
