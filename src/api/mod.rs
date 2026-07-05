use axum::{
    routing::{get, post, delete, put},
    Router,
};
use std::sync::Arc;
use std::path::PathBuf;
use tokio::sync::Mutex;
use crate::model::registry::ModelRegistry;
use crate::link::manager::LinkManager;
use crate::config::ConfigDisplay;
use crate::web;

mod handlers;
mod response;

pub use response::ApiResponse;

pub struct AppState {
    pub registry: Arc<Mutex<ModelRegistry>>,
    pub link_manager: LinkManager,
    pub scan_dirs: Arc<Mutex<Vec<PathBuf>>>,
    pub link_dir: PathBuf,
    pub display_config: ConfigDisplay,
}

pub fn create_router(
    registry: ModelRegistry,
    link_manager: LinkManager,
    scan_dirs: Vec<PathBuf>,
    link_dir: PathBuf,
    display_config: ConfigDisplay,
) -> Router {
    let state = Arc::new(AppState {
        registry: Arc::new(Mutex::new(registry)),
        link_manager,
        scan_dirs: Arc::new(Mutex::new(scan_dirs)),
        link_dir,
        display_config,
    });

    Router::new()
        .route("/api/models", get(handlers::list_models))
        .route("/api/links", post(handlers::create_link))
        .route("/api/links/{alias}", delete(handlers::delete_link))
        .route("/api/links/{alias}", put(handlers::update_link))
        .route("/api/links", get(handlers::list_links))
        .route("/api/config/scan_dirs", post(handlers::update_scan_dirs))
        .route("/api/reload", post(handlers::reload_models))
        .route("/", get(web::index_handler))
        .route("/config", get(web::config_handler))
        .with_state(state)
}