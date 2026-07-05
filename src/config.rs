use std::path::PathBuf;
use std::fs;
use std::sync::OnceLock;
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

// ============================================================
// 全局静态配置（初始化后只读）
// ============================================================

/// 程序全局配置，初始化后通过此静态变量读取
pub static CONFIG: OnceLock<AppConfig> = OnceLock::new();

// ============================================================
// AppConfig —— 所有字段均为 Option，由 ConfigLoader 按优先级合并
// ============================================================

/// 应用配置（所有字段 `Option<T>`，`None` 表示该来源未提供此值）
#[derive(Debug, Clone, Default)]
pub struct AppConfig {
    pub port: Option<u16>,
    pub host: Option<String>,
    pub scan_dirs: Option<Vec<PathBuf>>,
    pub link_dir: Option<PathBuf>,
    pub log: Option<String>,
    pub log_level: Option<String>,
}

impl AppConfig {
    /// 程序内置默认值（全部 `Some(...)`）
    pub fn defaults() -> Self {
        let home = dirs::home_dir().unwrap_or_else(|| PathBuf::from("."));
        AppConfig {
            port: Some(8090),
            host: Some("0.0.0.0".to_string()),
            scan_dirs: Some(vec![
                home.join(".ollama/models/blobs"),
                PathBuf::from("."),
            ]),
            link_dir: Some(home.join(".ggufy/models")),
            log: Some(String::new()), // 空字符串 = 仅控制台输出
            log_level: Some("info".to_string()),
        }
    }

    /// 用另一个 `AppConfig` 中的 `Some` 值覆盖自身
    fn merge_from(&mut self, other: &AppConfig) {
        if let Some(v) = other.port {
            self.port = Some(v);
        }
        if let Some(ref v) = other.host {
            self.host = Some(v.clone());
        }
        if let Some(ref v) = other.scan_dirs {
            self.scan_dirs = Some(v.clone());
        }
        if let Some(ref v) = other.link_dir {
            self.link_dir = Some(v.clone());
        }
        if let Some(ref v) = other.log {
            self.log = Some(v.clone());
        }
        if let Some(ref v) = other.log_level {
            self.log_level = Some(v.clone());
        }
    }
}

// ============================================================
// ConfigLoader —— 配置加载器
// ============================================================

/// 按优先级合并 4 个来源的配置
pub struct ConfigLoader;

impl ConfigLoader {
    /// 合并配置，优先级：`c1`(最高) > `c2` > `c3` > `c4`(最低)
    ///
    /// 合并规则：从 `c4` 开始，依次用 `c3`、`c2`、`c1` 中的 `Some` 值覆盖。
    pub fn load(c1: AppConfig, c2: AppConfig, c3: AppConfig, c4: AppConfig) -> AppConfig {
        let mut result = c4;
        result.merge_from(&c3); // 默认路径 INI
        result.merge_from(&c2); // --config 指定的 INI
        result.merge_from(&c1); // 命令行参数（最高优先级）
        result
    }
}

// ============================================================
// 来源转换：Cli → AppConfig
// ============================================================

impl From<&super::Cli> for AppConfig {
    fn from(cli: &super::Cli) -> Self {
        AppConfig {
            port: cli.port,
            host: cli.host.clone(),
            scan_dirs: cli.scan_dirs.as_ref().map(|dirs| {
                dirs.iter().map(PathBuf::from).collect()
            }),
            link_dir: cli.link_dir.clone().map(PathBuf::from),
            log: cli.log.clone(),
            log_level: cli.log_level.clone(),
        }
    }
}

// ============================================================
// 来源转换：IniConfig → AppConfig
// ============================================================

impl From<IniConfig> for AppConfig {
    fn from(ini: IniConfig) -> Self {
        AppConfig {
            port: ini.port,
            host: ini.host,
            scan_dirs: ini.scan_dirs.map(|dirs| {
                dirs.into_iter().map(PathBuf::from).collect()
            }),
            link_dir: ini.link_dir.map(PathBuf::from),
            log: ini.log,
            log_level: ini.log_level,
        }
    }
}

// ============================================================
// INI 配置解析（保持不变）
// ============================================================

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

    /// 从指定路径加载 INI 文件
    ///
    /// **文件必须存在**，否则返回错误（调用者应自行判断文件是否存在）。
    pub fn load_from(path: &std::path::Path) -> Result<Self> {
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

// ============================================================
// 配置展示（用于 /config 页面）
// ============================================================

/// 最终合并后的完整配置快照（含日志路径、INI 路径等运行时信息）
#[derive(Debug, Clone)]
pub struct ConfigDisplay {
    pub port: u16,
    pub host: String,
    pub scan_dirs: Vec<PathBuf>,
    pub link_dir: PathBuf,
    pub log_path: Option<String>,
    pub log_level: String,
    pub ini_path: Option<String>,
}

// ============================================================
// 持久化配置（API 保存的运行态配置，优先级最低）
// ============================================================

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
