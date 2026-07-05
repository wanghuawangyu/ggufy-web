use std::path::{Path, PathBuf};
use std::fs;
use symlink::symlink_file;
use crate::error::{AppError, Result};

#[derive(Debug, Clone)]
pub struct LinkManager {
    link_dir: PathBuf,
}

/// 清理别名：只保留字母数字、-、_、.，并确保以 .gguf 结尾
fn clean_alias(alias: &str) -> String {
    let mut cleaned: String = alias
        .chars()
        .filter(|c| c.is_alphanumeric() || *c == '-' || *c == '_' || *c == '.')
        .collect();
    if !cleaned.ends_with(".gguf") {
        cleaned.push_str(".gguf");
    }
    cleaned
}

impl LinkManager {
    pub fn new(link_dir: PathBuf) -> Self {
        LinkManager { link_dir }
    }

    pub fn create(&self, source: &Path, alias: &str) -> Result<PathBuf> {
        let alias_clean = clean_alias(alias);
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
        symlink_file(source, &link_path)
            .map_err(|e| AppError::Symlink(e.to_string()))?;
        Ok(link_path)
    }

    pub fn delete(&self, alias: &str) -> Result<()> {
        let alias_clean = clean_alias(alias);
        let link_path = self.link_dir.join(alias_clean);
        if !link_path.exists() {
            return Err(AppError::ModelNotFound(format!("{}", link_path.display())));
        }
        fs::remove_file(&link_path)?;
        Ok(())
    }

    pub fn update(&self, alias: &str, new_source: &Path) -> Result<PathBuf> {
        // 先创建新链接，成功后删除旧链接（原子性更好：不会丢失别名）
        let alias_clean = clean_alias(alias);
        let link_path = self.link_dir.join(&alias_clean);

        // 验证新源文件存在
        if !new_source.exists() {
            return Err(AppError::ModelNotFound(format!("{}", new_source.display())));
        }

        // 创建临时链接到新源文件
        let tmp_path = self.link_dir.join(format!(".tmp_{}", alias_clean));
        symlink_file(new_source, &tmp_path)
            .map_err(|e| AppError::Symlink(e.to_string()))?;

        // 删除旧链接
        if link_path.exists() {
            fs::remove_file(&link_path)?;
        }

        // 将临时链接重命名为正式链接
        fs::rename(&tmp_path, &link_path)?;
        Ok(link_path)
    }

    pub fn list_links(&self) -> Result<Vec<(PathBuf, PathBuf)>> {
        let mut links = Vec::new();
        if !self.link_dir.exists() {
            return Ok(links);
        }
        for entry in fs::read_dir(&self.link_dir)? {
            let entry = entry?;
            let path = entry.path();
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

    pub fn link_dir(&self) -> &Path {
        &self.link_dir
    }
}
