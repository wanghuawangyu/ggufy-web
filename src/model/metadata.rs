use std::path::{Path, PathBuf};
use gguf::GGUFHeader; // 使用 GGUFHeader 来读取文件头
use serde::Serialize;
use std::io::Read;
use std::fs::File;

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
        // 打开文件
        let mut file = File::open(path)
            .map_err(|e| AppError::Io(e))?;

        // 使用 gguf 库解析文件头
        let header = GGUFHeader::parse(&mut file)
            .map_err(|e| AppError::Gguf(e.to_string()))?;

        // 注意：gguf 0.1.2 的 GGUFHeader 只包含文件头信息（magic, version, n_tensors, n_kv），
        // 不包含 general.architecture 等元数据。
        // 我们需要手动读取元数据键值对。
        // 这里为了简化，从文件路径中提取一个合理的名称作为 fallback。
        let name = path.file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_string();

        // 由于无法直接从 GGUFHeader 获取 arch 和 size，我们将其设为默认值
        // 一个更完整的实现需要手动解析 KV 对，但这里先保持简单
        Ok(ModelMeta {
            path: path.to_path_buf(),
            arch: "unknown".to_string(),
            name,
            size: None,
        })
    }
}