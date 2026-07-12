use clap::Parser;
use std::path::{Path, PathBuf};
use tracing::info;
use tracing_subscriber::{self, filter::EnvFilter, fmt, layer::SubscriberExt, util::SubscriberInitExt, Layer};

mod api;
mod config;
mod error;
mod link;
mod model;
mod utils;
mod web;

use config::{AppConfig, ConfigLoader, IniConfig, PersistedConfig, ConfigDisplay, CONFIG};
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
    // ---- 0. 解析命令行参数 ----
    let cli = Cli::parse();

    // ---- 1. 构建 4 个配置来源 ----
    // c1: 命令行参数
    let c1 = AppConfig::from(&cli);

    // c2: --config 指定的 INI 文件（如果提供了 --config，文件必须存在）
    let c2: AppConfig = if let Some(ref config_path) = cli.config {
        let path = PathBuf::from(config_path);
        if !path.exists() {
            return Err(AppError::Config(format!(
                "Config file not found: {}",
                path.display()
            )));
        }
        let ini = IniConfig::load_from(&path)
            .map_err(|e| AppError::Config(e.to_string()))?;
        AppConfig::from(ini)
    } else {
        AppConfig::default() // 未提供 --config，全部 None
    };

    // c3: 默认路径 ~/.ggufy-web/config.ini（文件可以不存在）
    let default_ini_path = IniConfig::default_path();
    let c3 = if default_ini_path.exists() {
        let ini = IniConfig::load_from(&default_ini_path)
            .map_err(|e| AppError::Config(e.to_string()))?;
        AppConfig::from(ini)
    } else {
        AppConfig::default() // 文件不存在，全部 None
    };

    // c4: 程序内置默认值（全部 Some(...)）
    let c4 = AppConfig::defaults();

    // ---- 2. 按优先级合并（c3 ← c2 ← c1） ----
    let final_config = ConfigLoader::load(c1, c2.clone(), c3.clone(), c4);

    // ---- 3. 写入全局静态变量 ----
    let _ = CONFIG.set(final_config.clone());

    // ---- 4. println!() 输出最终配置到终端 ----
    let cfg = CONFIG.get().ok_or(AppError::Config("CONFIG not initialized before use".into()))?;
    println!("═══════════════════════════════════════════");
    println!("       GGUFy-Web 配置信息");
    println!("═══════════════════════════════════════════");
    println!("  监听端口  │ {}", cfg.port.unwrap_or(8090));
    println!("  监听地址  │ {}", cfg.host.as_deref().unwrap_or("0.0.0.0"));
    println!("  扫描目录  │ {:?}", cfg.scan_dirs.as_deref().unwrap_or(&[]));
    println!("  链接目录  │ {}", cfg.link_dir.as_deref().unwrap_or(Path::new("(未设置)")).display());
    let log_display = cfg.log.as_deref().unwrap_or("");
    if log_display.is_empty() {
        println!("  日志文件  │ （仅控制台输出）");
    } else {
        println!("  日志文件  │ {}", log_display);
    }
    println!("  日志级别  │ {}", cfg.log_level.as_deref().unwrap_or("info"));
    println!("───────────────────────────────────────────");
    if let Some(ref p) = cli.config {
        println!("  --config  │ {}", p);
    }
    if default_ini_path.exists() {
        println!("  默认 INI  │ {}", default_ini_path.display());
    }
    println!("═══════════════════════════════════════════");

    // ---- 5. 初始化日志（从全局 CONFIG 读取） ----
    let log_path = cfg.log.as_deref().filter(|s| !s.is_empty());
    let log_level = cfg.log_level.as_deref().unwrap_or("info");

    let env_filter = EnvFilter::try_new(format!(
        "ggufy_web={},tower_http={}", log_level, log_level
    ))
    .unwrap_or_else(|_| {
        // 硬编码回退，语法始终有效
        EnvFilter::try_new("ggufy_web=info,tower_http=debug")
            .unwrap_or_else(|_| {
                // parse_lossy 丢弃无效指令，永不失败
                EnvFilter::builder()
                    .with_regex(false)
                    .parse_lossy("info")
            })
    });

    if let Some(log_path) = log_path {
        // 控制台层：stdout + 颜色
        let console = fmt::Layer::new()
            .with_writer(std::io::stdout)
            .with_ansi(true)
            .with_filter(env_filter.clone());

        // 文件层：无颜色
        let writer = RotatingLogWriter::new(log_path, 20 * 1024 * 1024)?;
        let file = fmt::Layer::new()
            .with_writer(writer)
            .with_ansi(false)
            .with_filter(env_filter);

        tracing_subscriber::registry()
            .with(console)
            .with(file)
            .init();
    } else {
        // 仅控制台：stdout + 颜色
        fmt()
            .with_writer(std::io::stdout)
            .with_ansi(true)
            .with_env_filter(env_filter)
            .init();
    }

    // ---- 6. 加载持久化配置（用于运行时覆盖，优先级最低） ----
    let persisted = PersistedConfig::load().ok();

    // ---- 7. 确定最终使用的扫描目录和链接目录 ----
    // 检查是否有 CLI 或 INI 显式设置了这些值
    let cli_has_scan = cli.scan_dirs.is_some();
    let cli_has_link = cli.link_dir.is_some();
    let ini_has_scan = c2.scan_dirs.is_some() || c3.scan_dirs.is_some();
    let ini_has_link = c2.link_dir.is_some() || c3.link_dir.is_some();

    let scan_dirs = if cli_has_scan || ini_has_scan {
        cfg.scan_dirs.clone().unwrap_or_default()
    } else if let Some(ref p) = persisted {
        info!("Using persisted scan dirs from disk");
        p.scan_dirs.clone()
    } else {
        cfg.scan_dirs.clone().unwrap_or_default()
    };

    let default_link_dir =
        dirs::home_dir().unwrap_or_else(|| PathBuf::from(".")).join(".ggufy/models");
    let link_dir = if cli_has_link || ini_has_link {
        cfg.link_dir.clone().unwrap_or(default_link_dir.clone())
    } else if let Some(ref p) = persisted {
        info!("Using persisted link dir from disk");
        p.link_dir.clone()
    } else {
        cfg.link_dir.clone().unwrap_or(default_link_dir)
    };

    // 确保链接目录存在
    std::fs::create_dir_all(&link_dir)?;

    // ---- 8. 扫描模型 ----
    let registry = ModelRegistry::scan(&scan_dirs, Some(&link_dir))?;
    info!("Found {} models", registry.len());

    let link_manager = LinkManager::new(link_dir.clone());

    // ---- 9. 构建配置展示信息 ----
    let ini_path_display = cli.config.clone()
        .or_else(|| {
            if default_ini_path.exists() {
                Some(default_ini_path.display().to_string())
            } else {
                None
            }
        });
    let display_config = ConfigDisplay {
        port: cfg.port.unwrap_or(8090),
        host: cfg.host.clone().unwrap_or_else(|| "0.0.0.0".to_string()),
        scan_dirs: scan_dirs.clone(),
        link_dir: link_dir.clone(),
        log_path: cfg.log.clone().filter(|s| !s.is_empty()),
        log_level: cfg.log_level.clone().unwrap_or_else(|| "info".to_string()),
        ini_path: ini_path_display,
    };

    // ---- 10. 启动 HTTP 服务 ----
    let app = create_router(registry, link_manager, scan_dirs, link_dir.clone(), display_config);

    let host = cfg.host.as_deref().unwrap_or("0.0.0.0");
    let port = cfg.port.unwrap_or(8090);
    let listener = tokio::net::TcpListener::bind(format!("{}:{}", host, port)).await?;
    info!("Listening on http://{}:{}", host, port);
    axum::serve(listener, app).await?;

    Ok(())
}
