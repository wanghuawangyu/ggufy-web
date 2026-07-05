use std::collections::HashMap;
use std::path::{Path, PathBuf};
use walkdir::WalkDir;
use crate::error::Result;
use super::metadata::ModelMeta;

/// 判断 path 是否在 exclude 目录内（仅限目录前缀关系）
///
/// 关键设计：两端都不使用 canonicalize，因为：
/// 1. path 可能是软链接文件，canonicalize 会解析到目标路径，导致排除失效
/// 2. Windows 上 canonicalize 可能改变路径格式（如 \\?\ 前缀、大小写），导致比较失败
///
/// 解决方案：仅做绝对路径化，然后逐组件比较。
fn is_in_dir(path: &Path, exclude: &Path) -> bool {
    if exclude.as_os_str().is_empty() {
        return false;
    }
    // 将 exclude 转为绝对路径（不做 canonicalize）
    let ex_abs = if exclude.is_absolute() {
        exclude.to_path_buf()
    } else {
        let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
        cwd.join(exclude)
    };
    // 将 path 转为绝对路径（不做 canonicalize）
    let path_abs = if path.is_absolute() {
        path.to_path_buf()
    } else {
        let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
        cwd.join(path)
    };
    let comps_p: Vec<_> = path_abs.components().collect();
    let comps_e: Vec<_> = ex_abs.components().collect();
    if comps_p.len() < comps_e.len() {
        return false;
    }
    comps_p[..comps_e.len()] == comps_e[..]
}

#[derive(Debug, Default)]
pub struct ModelRegistry {
    models: Vec<ModelMeta>,
    // Optional: map from path to index
    path_index: HashMap<PathBuf, usize>,
}

impl ModelRegistry {
    pub fn reload(&mut self, scan_dirs: &[PathBuf], exclude_dir: Option<&PathBuf>) -> Result<()> {
        // 清空现有列表
        self.models.clear();
        self.path_index.clear();

        // 重新扫描
        for dir in scan_dirs {
            if !dir.exists() {
                continue;
            }
            // 跳过与 exclude_dir 相同的扫描目录
            if let Some(ex) = exclude_dir {
                if is_in_dir(dir, ex) {
                    continue;
                }
            }
            for entry in WalkDir::new(dir)
                .follow_links(false)
                .into_iter()
                .filter_map(|e| e.ok())
            {
                let path = entry.path();
                // 跳过 exclude_dir 内的文件（如软链接）
                if let Some(ex) = exclude_dir {
                    if is_in_dir(path, ex) {
                        continue;
                    }
                }
                if path.is_file() {
                    if let Ok(meta) = ModelMeta::from_path(path) {
                        self.add(meta);
                    }
                }
            }
        }
        Ok(())
    }

    pub fn scan(scan_dirs: &[PathBuf], exclude_dir: Option<&PathBuf>) -> Result<Self> {
        let mut registry = ModelRegistry::default();
        for dir in scan_dirs {
            if !dir.exists() {
                continue; // Skip missing directories
            }
            // 跳过与 exclude_dir 相同的扫描目录
            if let Some(ex) = exclude_dir {
                if is_in_dir(dir, ex) {
                    continue;
                }
            }
            for entry in WalkDir::new(dir)
                .follow_links(false)
                .into_iter()
                .filter_map(|e| e.ok())
            {
                let path = entry.path();
                // 跳过 exclude_dir 内的文件
                if let Some(ex) = exclude_dir {
                    if is_in_dir(path, ex) {
                        continue;
                    }
                }
                // Only process regular files and consider both .gguf and no-extension (Ollama blobs)
                if path.is_file() {
                    // Try to parse as GGUF; if fails, skip
                    if let Ok(meta) = ModelMeta::from_path(path) {
                        registry.add(meta);
                    }
                }
            }
        }
        Ok(registry)
    }

    fn add(&mut self, meta: ModelMeta) {
        let idx = self.models.len();
        self.path_index.insert(meta.path.clone(), idx);
        self.models.push(meta);
    }

    pub fn len(&self) -> usize {
        self.models.len()
    }

    pub fn list(&self) -> &[ModelMeta] {
        &self.models
    }

    pub fn find_by_path(&self, path: &Path) -> Option<&ModelMeta> {
        self.path_index.get(path).and_then(|&idx| self.models.get(idx))
    }
}