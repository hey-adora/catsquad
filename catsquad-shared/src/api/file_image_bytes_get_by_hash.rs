use crate::i64_to_str;

pub const LINK_API_FILE_IMAGE_BYTES_GET_BY_HASH: &str = "/api/file/image/{file_hash}";

pub fn link_relative_file_image_bytes_get_by_hash(file_hash: i64) -> String {
    format!("/api/file/image/{}", file_hash)
}

#[derive(Clone, serde::Deserialize, serde::Serialize)]
pub struct FileImageBytesGetByHashParams {
    pub file_hash: i64,
}

#[derive(
    Default, Clone, Debug, serde::Serialize, serde::Deserialize, PartialEq, thiserror::Error,
)]
pub enum FileImageBytesGetByHashErr {
    #[error("file not found")]
    FileNotFound,

    #[error("unauthorized {0}")]
    Unauthorized(String),

    #[default]
    #[error("internal server err")]
    InternalServerErr,
}
