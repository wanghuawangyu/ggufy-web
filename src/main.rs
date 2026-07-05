use clap::Parser;
use tracing::info;
use tracing_subscriber;

mod api;
mod config;
mod error;
mod link;
mod model;
mod utils;
mod web;

use config::{AppConfig, PersistedConfig};
use error::Result;
use model::registry::ModelRegistry;
use link::manager::LinkManager;
use api::create_router;

#[derive(Parser)]
#[command(name = "ggufy-web")]
#[command(about = "Web UI for managing GGUF model aliases", long_about = None)]
struct Cli {
    #[arg(short, long, default_value_t = 8080)]
    port: u16,
    #[arg(short, long, value_delimiter = ',')]
    scan_dirs: Option<Vec<String>>,
    #[arg(short, long)]
    link_dir: Option<String>,
}

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter("ggufy_web=info,tower_http=debug")
        .init();

    let cli = Cli::parse();

    // 尝试加载持久化配置，若不存在则从CLI构建
    let (scan_dirs, link_dir) = if let Ok(persisted) = PersistedConfig::load() {
        info!("Loaded persisted config from disk");
        (persisted.scan_dirs, persisted.link_dir)
    } else {
        info!("No persisted config, using CLI defaults");
        let config = AppConfig::from_cli(cli)?;
        (config.scan_dirs, config.link_dir)
    };

    // 确保链接目录存在
    std::fs::create_dir_all(&link_dir)?;

    // 扫描模型
    let registry = ModelRegistry::scan(&scan_dirs)?;
    info!("Found {} models", registry.len());

    let link_manager = LinkManager::new(link_dir);

    let app = create_router(registry, link_manager, scan_dirs);

    let listener = tokio::net::TcpListener::bind(format!("0.0.0.0:{}", 8080)).await?;
    info!("Listening on http://localhost:{}", 8080);
    axum::serve(listener, app).await?;

    Ok(())
}