#![allow(dead_code)]

use std::path::{Path, PathBuf};
use std::fs;
use crate::error::Result;

pub fn ensure_dir_exists(path: &Path) -> Result<()> {
    if !path.exists() {
        fs::create_dir_all(path)?;
    }
    Ok(())
}

pub fn is_symlink(path: &Path) -> bool {
    fs::symlink_metadata(path)
        .map(|m| m.file_type().is_symlink())
        .unwrap_or(false)
}

pub fn resolve_symlink(path: &Path) -> Result<PathBuf> {
    fs::read_link(path).map_err(|e| e.into())
}

pub fn get_absolute_path(path: &Path) -> Result<PathBuf> {
    if path.is_absolute() {
        Ok(path.to_path_buf())
    } else {
        std::env::current_dir().map(|cwd| cwd.join(path))
    }
    .map_err(|e| e.into())
}