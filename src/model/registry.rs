use std::collections::HashMap;
use std::path::{Path, PathBuf};
use walkdir::WalkDir;
use crate::error::Result;
use super::metadata::ModelMeta;

#[derive(Debug, Default)]
pub struct ModelRegistry {
    models: Vec<ModelMeta>,
    // Optional: map from path to index
    path_index: HashMap<PathBuf, usize>,
}

impl ModelRegistry {
    pub fn reload(&mut self, scan_dirs: &[PathBuf]) -> Result<()> {
        // 清空现有列表
        self.models.clear();
        self.path_index.clear();

        // 重新扫描
        for dir in scan_dirs {
            if !dir.exists() {
                continue;
            }
            for entry in WalkDir::new(dir)
                .follow_links(false)
                .into_iter()
                .filter_map(|e| e.ok())
            {
                let path = entry.path();
                if path.is_file() {
                    if let Ok(meta) = ModelMeta::from_path(path) {
                        self.add(meta);
                    }
                }
            }
        }
        Ok(())
    }

    pub fn scan(scan_dirs: &[PathBuf]) -> Result<Self> {
        let mut registry = ModelRegistry::default();
        for dir in scan_dirs {
            if !dir.exists() {
                continue; // Skip missing directories
            }
            for entry in WalkDir::new(dir)
                .follow_links(false)
                .into_iter()
                .filter_map(|e| e.ok())
            {
                let path = entry.path();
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

    pub fn is_empty(&self) -> bool {
        self.models.is_empty()
    }

    pub fn list(&self) -> &[ModelMeta] {
        &self.models
    }

    pub fn find_by_path(&self, path: &Path) -> Option<&ModelMeta> {
        self.path_index.get(path).and_then(|&idx| self.models.get(idx))
    }

    pub fn find_by_alias(&self, alias: &str) -> Option<&ModelMeta> {
        // We can search by name or other fields, but here we rely on alias to path mapping managed externally.
        // This method is not used in core logic; we keep it for potential extension.
        None
    }
}