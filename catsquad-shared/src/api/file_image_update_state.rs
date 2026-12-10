use crate::FileImageState;

pub const LINK_API_FILE_IMAGE_UPDATE_STATE: &str = "/api/file/image/{file_hash}/state/{file_state}";

pub fn link_relative_file_image_update_state(file_hash: i64, state: FileImageState) -> String {
    format!("/api/file/image/{}/state/{}", file_hash, state.as_str())
}

#[derive(Clone, serde::Deserialize, serde::Serialize)]
pub struct FileImageUpdateStateParams {
    pub file_hash: i64,
    pub file_state: String,
}

#[derive(
    Default, Clone, Debug, serde::Serialize, serde::Deserialize, PartialEq, thiserror::Error,
)]
pub enum FileImageUpdateStateErr {
    #[error("file not found")]
    FileNotFound,

    #[error("unauthorized {0}")]
    Unauthorized(String),

    #[error("bad request {0}")]
    BadRequest(String),

    #[default]
    #[error("internal server err")]
    InternalServerErr,
}
