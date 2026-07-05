use clap::Parser;
use tracing::info;
use tracing_subscriber::{self, filter::EnvFilter, fmt};

mod api;
mod config;
mod error;
mod link;
mod model;
mod utils;
mod web;

use config::{IniConfig, ResolvedConfig, PersistedConfig};
use error::{AppError, Result};
use model::registry::ModelRegistry;
use link::manager::LinkManager;
use api::create_router;
use utils::log::RotatingLogWriter;

#[derive(Parser)]
#[command(name = "ggufy-web")]
#[command(about = "Web UI for managing GGUF model aliases", long_about = None)]
struct Cli {
    /// INI 配置文件路径（默认: ~/.ggufy-web/config.ini）
    #[arg(short, long)]
    config: Option<String>,

    /// 监听端口
    #[arg(short, long)]
    port: Option<u16>,

    /// 监听 IP 地址
    #[arg(short = 'H', long)]
    host: Option<String>,

    /// 逗号分隔的要扫描的目录列表
    #[arg(short, long, value_delimiter = ',')]
    scan_dirs: Option<Vec<String>>,

    /// 软链接别名存放目录
    #[arg(short, long)]
    link_dir: Option<String>,

    /// 日志文件路径（指定后日志写入文件并自动绕接为 zip）
    #[arg(long)]
    log: Option<String>,

    /// 日志级别: trace, debug, info, warn, error
    #[arg(long)]
    log_level: Option<String>,
}

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();

    // ---- 1. 确定 INI 配置文件路径，提前加载（为了让日志配置能从 INI 读取） ----
    let ini_path = cli.config.clone()
        .map(std::path::PathBuf::from)
        .or_else(|| Some(IniConfig::default_path()));

    let ini = if let Some(ref path) = ini_path {
        if path.exists() {
            IniConfig::load_from(path)
                .map_err(|e| AppError::Config(e.to_string()))?
        } else {
            IniConfig::default()
        }
    } else {
        IniConfig::default()
    };

    // ---- 2. 初始化日志（优先级：CLI > INI > 默认值） ----
    let log_path = cli.log.clone().or_else(|| ini.log.clone());
    let log_level = cli.log_level.clone().unwrap_or_else(|| {
        ini.log_level.clone().unwrap_or_else(|| "info".to_string())
    });

    let env_filter = EnvFilter::try_new(format!(
        "ggufy_web={},tower_http={}", log_level, log_level
    ))
    .unwrap_or_else(|_| {
        EnvFilter::try_new("ggufy_web=info,tower_http=debug").unwrap()
    });

    if let Some(ref log_path) = log_path {
        let writer = RotatingLogWriter::new(log_path, 20 * 1024 * 1024);
        fmt()
            .with_env_filter(env_filter)
            .with_writer(writer)
            .init();
    } else {
        fmt()
            .with_env_filter(env_filter)
            .init();
    }

    // 记录加载来源
    if let Some(ref path) = ini_path {
        if path.exists() {
            info!("Loaded config from: {}", path.display());
        } else {
            info!("Config file not found at: {}", path.display());
        }
    }

    // ---- 3. 合并配置（优先级：CLI > INI > 默认值） ----
    let cfg = ResolvedConfig::merge(&cli, &ini);

    let port = cfg.port;
    let host = cfg.host.clone();

    // ---- 4. 持久化配置（API 保存的运行态配置）优先级最低 ----
    // 完整优先级链：CLI > INI > PersistedConfig > 默认值
    let persisted = PersistedConfig::load().ok();

    let scan_dirs = if cli.scan_dirs.is_some() || ini.scan_dirs.is_some() {
        cfg.scan_dirs
    } else if let Some(ref p) = persisted {
        info!("Using persisted scan dirs from disk");
        p.scan_dirs.clone()
    } else {
        cfg.scan_dirs
    };

    let link_dir = if cli.link_dir.is_some() || ini.link_dir.is_some() {
        cfg.link_dir
    } else if let Some(ref p) = persisted {
        info!("Using persisted link dir from disk");
        p.link_dir.clone()
    } else {
        cfg.link_dir
    };

    // 确保链接目录存在
    std::fs::create_dir_all(&link_dir)?;

    // 扫描模型
    let registry = ModelRegistry::scan(&scan_dirs)?;
    info!("Found {} models", registry.len());

    let link_manager = LinkManager::new(link_dir);

    let app = create_router(registry, link_manager, scan_dirs);

    let listener = tokio::net::TcpListener::bind(format!("{}:{}", host, port)).await?;
    info!("Listening on http://{}:{}", host, port);
    axum::serve(listener, app).await?;

    Ok(())
}
