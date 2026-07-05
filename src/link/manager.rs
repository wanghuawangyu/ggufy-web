use std::path::{Path, PathBuf};
use std::fs;
use symlink::symlink_file;
use crate::error::{AppError, Result};
use super::resolver::LinkResolver;

#[derive(Debug, Clone)]
pub struct LinkManager {
    link_dir: PathBuf,
    resolver: LinkResolver,
}

impl LinkManager {
    pub fn new(link_dir: PathBuf) -> Self {
        let resolver = LinkResolver::new(link_dir.clone());
        LinkManager { link_dir, resolver }
    }

    pub fn create(&self, source: &Path, alias: &str) -> Result<PathBuf> {
        let alias_clean = self.resolver.clean_alias(alias);
        if alias_clean.is_empty() {
            return Err(AppError::InvalidAlias("Alias cannot be empty".to_string()));
        }
        let link_path = self.link_dir.join(&alias_clean);
        if link_path.exists() {
            return Err(AppError::AliasExists(format!("{}", link_path.display())));
        }
        if !source.exists() {
            return Err(AppError::ModelNotFound(format!("{}", source.display())));
        }
        // 使用 symlink_file（来自symlink crate）
        symlink_file(source, &link_path)
            .map_err(|e| AppError::Symlink(e.to_string()))?;
        Ok(link_path)
    }

    pub fn delete(&self, alias: &str) -> Result<()> {
        let alias_clean = self.resolver.clean_alias(alias);
        let link_path = self.link_dir.join(alias_clean);
        if !link_path.exists() {
            return Err(AppError::ModelNotFound(format!("{}", link_path.display())));
        }
        // 使用std::fs::remove_file（软链接也是文件）
        fs::remove_file(&link_path)?;
        Ok(())
    }

    pub fn update(&self, alias: &str, new_source: &Path) -> Result<PathBuf> {
        self.delete(alias)?;
        self.create(new_source, alias)
    }

    pub fn list_links(&self) -> Result<Vec<(PathBuf, PathBuf)>> {
        let mut links = Vec::new();
        if !self.link_dir.exists() {
            return Ok(links);
        }
        for entry in fs::read_dir(&self.link_dir)? {
            let entry = entry?;
            let path = entry.path();
            // 使用std::fs::symlink_metadata判断是否为软链接
            if let Ok(meta) = fs::symlink_metadata(&path) {
                if meta.file_type().is_symlink() {
                    if let Ok(target) = fs::read_link(&path) {
                        links.push((path, target));
                    }
                }
            }
        }
        Ok(links)
    }

    pub fn link_exists(&self, alias: &str) -> bool {
        let alias_clean = self.resolver.clean_alias(alias);
        self.link_dir.join(alias_clean).exists()
    }

    pub fn link_dir(&self) -> &Path {
        &self.link_dir
    }
}