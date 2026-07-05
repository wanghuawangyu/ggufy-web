use axum::{
    http::StatusCode,
    response::{IntoResponse, Json},
};
use serde_json::json;
use thiserror::Error;

pub type Result<T> = std::result::Result<T, AppError>;

#[derive(Error, Debug)]
pub enum AppError {
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
    #[error("GGUF error: {0}")]
    Gguf(String),            // 不再依赖gguf::Error，直接存字符串
    #[error("Symlink error: {0}")]
    Symlink(String),         // 同理
    #[error("Model not found: {0}")]
    ModelNotFound(String),
    #[error("Alias already exists: {0}")]
    AliasExists(String),
    #[error("Invalid alias: {0}")]
    InvalidAlias(String),
    #[error("Config error: {0}")]
    Config(String),
    #[error("Other: {0}")]
    Other(String),
}

// 实现从gguf错误转换
// impl From<gguf::GgufError> for AppError {
//     fn from(e: gguf::GgufError) -> Self {
//         AppError::Gguf(e.to_string())
//     }
// }

// 从symlink错误转换（但symlink错误类型不存在，我们使用std::io::Error）
// 我们直接使用std::io::Error，因为symlink函数返回io::Result

impl IntoResponse for AppError {
    fn into_response(self) -> axum::response::Response {
        let (status, message) = match &self {
            AppError::ModelNotFound(_) => (StatusCode::NOT_FOUND, self.to_string()),
            AppError::AliasExists(_) => (StatusCode::CONFLICT, self.to_string()),
            AppError::InvalidAlias(_) => (StatusCode::BAD_REQUEST, self.to_string()),
            _ => (StatusCode::INTERNAL_SERVER_ERROR, self.to_string()),
        };
        let body = Json(json!({
            "success": false,
            "error": message,
        }));
        (status, body).into_response()
    }
}