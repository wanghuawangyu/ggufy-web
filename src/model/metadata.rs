use std::path::{Path, PathBuf};
use gguf::GGUFFile;
use serde::Serialize;
use std::fs;

use crate::error::{AppError, Result};

#[derive(Debug, Clone, Serialize)]
pub struct ModelMeta {
    pub path: PathBuf,
    pub arch: String,
    pub name: String,
    pub size: Option<String>,
}

impl ModelMeta {
    pub fn from_path(path: &Path) -> Result<Self> {
        // 读取文件到内存（仅读取前一部分即可，这里简单读取整个小文件头）
        let buf = fs::read(path)
            .map_err(AppError::Io)?;

        // 使用 gguf 库解析文件
        let file = GGUFFile::read(&buf)
            .map_err(AppError::Gguf)?
            .ok_or_else(|| AppError::Gguf("Incomplete GGUF file".to_string()))?;

        // 从元数据中提取架构信息
        let arch = file.header.metadata.iter()
            .find(|m| m.key == "general.architecture")
            .and_then(|m| {
                if let gguf::GGUFMetadataValue::String(s) = &m.value {
                    Some(s.clone())
                } else {
                    None
                }
            })
            .unwrap_or_else(|| "unknown".to_string());

        // 优先从 GGUF 元数据提取 general.name，回退到文件名
        let name = file.header.metadata.iter()
            .find(|m| m.key == "general.name")
            .and_then(|m| {
                if let gguf::GGUFMetadataValue::String(s) = &m.value {
                    Some(s.clone())
                } else {
                    None
                }
            })
            .or_else(|| {
                path.file_name()
                    .map(|n| n.to_string_lossy().to_string())
            })
            .unwrap_or_else(|| "unknown".to_string());

        // 获取文件大小
        let file_size = std::fs::metadata(path).ok().map(|m| m.len());
        let size = file_size.map(|s| {
            if s < 1024 {
                format!("{} B", s)
            } else if s < 1024 * 1024 {
                format!("{:.1} KiB", s as f64 / 1024.0)
            } else if s < 1024 * 1024 * 1024 {
                format!("{:.1} MiB", s as f64 / (1024.0 * 1024.0))
            } else {
                format!("{:.2} GiB", s as f64 / (1024.0 * 1024.0 * 1024.0))
            }
        });

        Ok(ModelMeta {
            path: path.to_path_buf(),
            arch,
            name,
            size,
        })
    }
}