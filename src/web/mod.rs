use askama::Template;
use axum::{extract::State, response::Html};
use std::sync::Arc;

use crate::api::AppState;
use crate::error::AppError;

const STYLE_CSS: &str = include_str!("assets/style.css");

#[derive(Template)]
#[template(path = "index.html")]
struct IndexTemplate {
    style_css: &'static str,
    app_js: &'static str,
    scan_dirs: String,
}

#[derive(Template)]
#[template(path = "config.html")]
struct ConfigTemplate {
    style_css: &'static str,
    port: u16,
    host: String,
    scan_dirs: String,
    link_dir: String,
    log_path: String,
    log_level: String,
    ini_path: String,
}

pub async fn index_handler(
    State(state): State<Arc<AppState>>,
) -> std::result::Result<Html<String>, AppError> {
    let dirs = state.scan_dirs.lock().await;
    let scan_dirs = dirs.iter()
        .map(|p| p.display().to_string())
        .collect::<Vec<_>>()
        .join(", ");
    drop(dirs);

    let tmpl = IndexTemplate {
        style_css: STYLE_CSS,
        app_js: include_str!("assets/app.js"),
        scan_dirs,
    };
    let rendered = tmpl.render().map_err(|e| AppError::Config(e.to_string()))?;
    Ok(Html(rendered))
}

pub async fn config_handler(
    State(state): State<Arc<AppState>>,
) -> std::result::Result<Html<String>, AppError> {
    let cfg = &state.display_config;

    let scan_dirs = cfg.scan_dirs.iter()
        .map(|p| p.display().to_string())
        .collect::<Vec<_>>()
        .join(", ");
    let log_path = cfg.log_path.clone().unwrap_or_else(|| "（未设置，输出到控制台）".to_string());
    let ini_path = cfg.ini_path.clone().unwrap_or_else(|| "（未使用）".to_string());

    let tmpl = ConfigTemplate {
        style_css: STYLE_CSS,
        port: cfg.port,
        host: cfg.host.clone(),
        scan_dirs,
        link_dir: cfg.link_dir.display().to_string(),
        log_path,
        log_level: cfg.log_level.clone(),
        ini_path,
    };
    let rendered = tmpl.render().map_err(|e| AppError::Config(e.to_string()))?;
    Ok(Html(rendered))
}
