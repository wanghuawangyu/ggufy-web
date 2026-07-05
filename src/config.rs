use std::path::PathBuf;
use std::fs;
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

// ---------- INI 配置 ----------

/// 从 INI 文件解析出的原始配置值（均为 Option<String>，表示可能缺失）
#[derive(Debug, Default, Clone)]
pub struct IniConfig {
    pub port: Option<u16>,
    pub host: Option<String>,
    pub scan_dirs: Option<Vec<String>>,
    pub link_dir: Option<String>,
    pub log: Option<String>,
    pub log_level: Option<String>,
}

impl IniConfig {
    /// 获取 INI 配置文件的默认路径
    /// Unix:   ~/.ggufy-web/config.ini
    /// Windows: C:\Users\<username>\.ggufy-web\config.ini
    pub fn default_path() -> PathBuf {
        let home = dirs::home_dir().unwrap_or_else(|| PathBuf::from("."));
        home.join(".ggufy-web").join("config.ini")
    }

    /// 从指定路径加载 INI 文件，若文件不存在则返回 `Ok(IniConfig::default())`
    pub fn load_from(path: &std::path::Path) -> Result<Self> {
        if !path.exists() {
            return Ok(IniConfig::default());
        }
        let content = fs::read_to_string(path)
            .with_context(|| format!("Failed to read config file: {}", path.display()))?;
        Self::parse(&content)
    }

    /// 解析 INI 字符串内容（手动解析，避免 rust-ini 库对 Windows 路径的 \ 进行转义处理）
    pub fn parse(content: &str) -> Result<Self> {
        let mut cfg = IniConfig::default();
        let mut in_general = false;

        for line in content.lines() {
            let line = line.trim();

            // 跳过空行和注释
            if line.is_empty() || line.starts_with(';') || line.starts_with('#') {
                continue;
            }

            // 节头
            if line.starts_with('[') && line.ends_with(']') {
                let section = &line[1..line.len() - 1];
                in_general = section.trim().eq_ignore_ascii_case("general");
                continue;
            }

            if !in_general {
                continue;
            }

            // 解析 key = value（支持 = 两边带空格）
            if let Some(eq_pos) = line.find('=') {
                let key = line[..eq_pos].trim();
                let value = line[eq_pos + 1..].trim().to_string();

                match key {
                    "port" => {
                        cfg.port = Some(value.parse().map_err(|e|
                            anyhow::anyhow!("Invalid port value '{}': {}", value, e)
                        )?);
                    }
                    "host" => cfg.host = Some(value),
                    "scan_dirs" => {
                        let dirs: Vec<String> = value.split(',')
                            .map(|s| s.trim().to_string())
                            .filter(|s| !s.is_empty())
                            .collect();
                        if !dirs.is_empty() {
                            cfg.scan_dirs = Some(dirs);
                        }
                    }
                    "link_dir" => cfg.link_dir = Some(value),
                    "log" => cfg.log = Some(value),
                    "log_level" => cfg.log_level = Some(value),
                    _ => {} // 忽略未知键
                }
            }
        }
        Ok(cfg)
    }
}

// ---------- 合并后的配置 ----------

/// 最终合并后的完整配置（所有字段均有值）
#[derive(Debug, Clone)]
pub struct ResolvedConfig {
    pub port: u16,
    pub host: String,
    pub scan_dirs: Vec<PathBuf>,
    pub link_dir: PathBuf,
    pub log_level: String,
}

impl ResolvedConfig {
    /// 默认值
    pub fn defaults() -> Self {
        let home = dirs::home_dir().unwrap_or_else(|| PathBuf::from("."));
        ResolvedConfig {
            port: 8090,
            host: "0.0.0.0".to_string(),
            scan_dirs: vec![
                home.join(".ollama/models/blobs"),
                PathBuf::from("."),
            ],
            link_dir: home.join(".ggufy/models"),
            log_level: "info".to_string(),
        }
    }

    /// 合并 CLI、INI 配置、默认值（优先级：CLI > INI > 默认值）
    pub fn merge(cli: &super::Cli, ini: &IniConfig) -> Self {
        let defaults = Self::defaults();

        // port
        let port = cli.port.or(ini.port).unwrap_or(defaults.port);

        // host
        let host = cli.host.clone()
            .or_else(|| ini.host.clone())
            .unwrap_or(defaults.host);

        // scan_dirs
        let scan_dirs = if let Some(dirs) = &cli.scan_dirs {
            dirs.iter().map(PathBuf::from).collect()
        } else if let Some(dirs) = &ini.scan_dirs {
            dirs.iter().map(PathBuf::from).collect()
        } else {
            defaults.scan_dirs
        };

        // link_dir
        let link_dir = cli.link_dir.clone()
            .or_else(|| ini.link_dir.clone())
            .map(PathBuf::from)
            .unwrap_or(defaults.link_dir);

        // log_level
        let log_level = cli.log_level.clone()
            .or_else(|| ini.log_level.clone())
            .unwrap_or(defaults.log_level);

        ResolvedConfig {
            port,
            host,
            scan_dirs,
            link_dir,
            log_level,
        }
    }
}

// ---------- JSON 持久化配置（供 API 使用） ----------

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
