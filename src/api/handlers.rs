use axum::{
    extract::{Path, State},
    Json,
};
use serde::Deserialize;
use std::path::PathBuf;
use std::sync::Arc;
use tokio::sync::Mutex;

use crate::error::{AppError, Result};
use crate::api::{AppState, ApiResponse};
use crate::model::ModelMeta;
use crate::link::manager::LinkManager;
use crate::config::PersistedConfig;   // 新增导入

#[derive(Debug, Deserialize)]
pub struct CreateLinkRequest {
    pub source_path: String,
    pub alias: String,
}

#[derive(Debug, Deserialize)]
pub struct UpdateLinkRequest {
    pub new_source_path: String,
}

#[derive(Debug, Deserialize)]
pub struct UpdateScanDirsRequest {
    pub dirs: Vec<String>,
}

#[derive(Debug, serde::Serialize)]
pub struct ModelWithLinkStatus {
    pub path: String,
    pub arch: String,
    pub name: String,
    pub size: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub alias: Option<String>,
}

// ---------- Handlers ----------

pub async fn list_models(
    State(state): State<Arc<AppState>>,
) -> Result<Json<ApiResponse<Vec<ModelWithLinkStatus>>>> {
    let registry = state.registry.lock().await;
    let links = state.link_manager.list_links()?;
    let mut alias_map = std::collections::HashMap::new();
    for (link_path, target) in links {
        if let Some(alias) = link_path.file_name().and_then(|n| n.to_str()) {
            alias_map.insert(target, alias.to_string());
        }
    }
    let models: Vec<ModelWithLinkStatus> = registry
        .list()
        .iter()
        .map(|meta| {
            let alias = alias_map.get(&meta.path).cloned();
            ModelWithLinkStatus {
                path: meta.path.display().to_string(),
                arch: meta.arch.clone(),
                name: meta.name.clone(),
                size: meta.size.clone(),
                alias,
            }
        })
        .collect();
    Ok(Json(ApiResponse::success(models)))
}

pub async fn create_link(
    State(state): State<Arc<AppState>>,
    Json(req): Json<CreateLinkRequest>,
) -> Result<Json<ApiResponse<String>>> {
    let source_path = PathBuf::from(&req.source_path);
    let registry = state.registry.lock().await;
    if registry.find_by_path(&source_path).is_none() {
        return Err(AppError::ModelNotFound(req.source_path));
    }
    drop(registry); // 释放锁
    let link_path = state.link_manager.create(&source_path, &req.alias)?;
    let alias = link_path.file_name().unwrap_or_default().to_string_lossy().to_string();
    Ok(Json(ApiResponse::success(alias)))
}

pub async fn delete_link(
    State(state): State<Arc<AppState>>,
    Path(alias): Path<String>,
) -> Result<Json<ApiResponse<String>>> {
    state.link_manager.delete(&alias)?;
    Ok(Json(ApiResponse::success(alias)))
}

pub async fn update_link(
    State(state): State<Arc<AppState>>,
    Path(alias): Path<String>,
    Json(req): Json<UpdateLinkRequest>,
) -> Result<Json<ApiResponse<String>>> {
    let new_source = PathBuf::from(&req.new_source_path);
    let registry = state.registry.lock().await;
    if registry.find_by_path(&new_source).is_none() {
        return Err(AppError::ModelNotFound(req.new_source_path));
    }
    drop(registry);
    let link_path = state.link_manager.update(&alias, &new_source)?;
    let new_alias = link_path.file_name().unwrap_or_default().to_string_lossy().to_string();
    Ok(Json(ApiResponse::success(new_alias)))
}

pub async fn list_links(
    State(state): State<Arc<AppState>>,
) -> Result<Json<ApiResponse<Vec<(String, String)>>>> {
    let links = state.link_manager.list_links()?;
    let list = links
        .into_iter()
        .map(|(link_path, target)| {
            let alias = link_path.file_name().unwrap_or_default().to_string_lossy().to_string();
            let target_str = target.display().to_string();
            (alias, target_str)
        })
        .collect();
    Ok(Json(ApiResponse::success(list)))
}

// 新增：更新扫描目录（并持久化）
pub async fn update_scan_dirs(
    State(state): State<Arc<AppState>>,
    Json(req): Json<UpdateScanDirsRequest>,
) -> Result<Json<ApiResponse<Vec<String>>>> {
    let new_dirs: Vec<PathBuf> = req.dirs.into_iter().map(PathBuf::from).collect();
    // 更新内存中的扫描目录
    {
        let mut scan_dirs = state.scan_dirs.lock().await;
        *scan_dirs = new_dirs.clone();
    }
    // 持久化到磁盘
    let config = PersistedConfig {
        scan_dirs: new_dirs.clone(),
        link_dir: state.link_manager.link_dir().to_path_buf(),
    };
    if let Err(e) = config.save() {
        eprintln!("Warning: Failed to save config: {}", e);
    }
    let dirs_str: Vec<String> = new_dirs.iter().map(|p| p.display().to_string()).collect();
    Ok(Json(ApiResponse::success(dirs_str)))
}

// 新增：重新扫描模型
pub async fn reload_models(
    State(state): State<Arc<AppState>>,
) -> Result<Json<ApiResponse<usize>>> {
    let scan_dirs = state.scan_dirs.lock().await;
    let mut registry = state.registry.lock().await;
    registry.reload(&scan_dirs)?;
    let count = registry.len();
    Ok(Json(ApiResponse::success(count)))
}