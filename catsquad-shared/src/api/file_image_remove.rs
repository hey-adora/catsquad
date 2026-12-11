pub const LINK_API_IMAGE_REMOVE: &str = "/api/file/image/{file_hash}";

pub fn link_relative_file_image_remove(file_hash: i64) -> String {
    format!("/api/file/image/{}", file_hash)
}

#[derive(Clone, serde::Deserialize, serde::Serialize)]
pub struct FileImageRemoveParams {
    pub file_hash: i64,
}

#[derive(
    Default, thiserror::Error, Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize,
)]
pub enum FileImageRemoveErr {
    #[error("file not found")]
    FileNotFound,

    #[default]
    #[error("internal server errr")]
    InternalServerErr,

    #[error("unauthorized")]
    Unauthorized(String),
}
