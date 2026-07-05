use std::path::{Path, PathBuf};
use std::fs;
use clap::Parser;
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use dirs;

#[derive(Debug, Clone)]
pub struct AppConfig {
    pub scan_dirs: Vec<PathBuf>,
    pub link_dir: PathBuf,
    pub port: u16,
}

impl AppConfig {
    pub fn from_cli(cli: super::Cli) -> Result<Self> {
        let home = dirs::home_dir().context("Could not determine home directory")?;
        let default_scan_dirs = vec![
            home.join(".ollama/models/blobs"),
            PathBuf::from("."),
        ];
        let scan_dirs = if let Some(dirs) = cli.scan_dirs {
            dirs.into_iter().map(PathBuf::from).collect()
        } else {
            default_scan_dirs
        };
        let link_dir = if let Some(dir) = cli.link_dir {
            PathBuf::from(dir)
        } else {
            home.join(".ggufy/models")
        };
        Ok(AppConfig { scan_dirs, link_dir, port: cli.port })
    }
}

// ---------- 持久化配置 ----------
#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct PersistedConfig {
    pub scan_dirs: Vec<PathBuf>,
    pub link_dir: PathBuf,
}

impl PersistedConfig {
    pub fn path() -> PathBuf {
        let home = dirs::home_dir().unwrap_or_else(|| PathBuf::from("."));
        home.join(".config/ggufy-web/config.json")
    }

    pub fn load() -> Result<Self> {
        let path = Self::path();
        if path.exists() {
            let content = fs::read_to_string(&path)?;
            Ok(serde_json::from_str(&content)?)
        } else {
            anyhow::bail!("Config file not found")
        }
    }

    pub fn save(&self) -> Result<()> {
        let path = Self::path();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let content = serde_json::to_string_pretty(self)?;
        fs::write(path, content)?;
        Ok(())
    }
}