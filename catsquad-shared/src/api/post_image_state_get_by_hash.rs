use crate::FileImageState;

pub const LINK_API_POST_FILE_STATE_GET_BY_HASH: &str = "/api/file/{file_hash}/state";

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize, PartialEq)]
pub struct FileImageGetStateByHashRes {
    pub state: FileImageState,
}

#[derive(Clone, serde::Deserialize, serde::Serialize)]
pub struct FileImageGetStateByHashParams {
    // pub post_id: i64,
    pub file_hash: i64,
}

pub fn link_relative_file_image_get_file_state_by_hash(file_hash: i64) -> String {
    format!("/api/file/{}/state", file_hash)
}

#[derive(
    Default, Clone, Debug, serde::Serialize, serde::Deserialize, PartialEq, thiserror::Error,
)]
pub enum FileImageStateGetByHashErr {
    #[error("post file not found")]
    FileNotFound,

    // #[error("unauthorized {0}")]
    // Unauthorized(String),
    #[default]
    #[error("internal server err")]
    InternalServerErr,
    // #[error("post not found")]
    // PostNotFound,

    // // #[error("bad request {0}")]
    // // BadRequest(String),
    // #[error("unauthorized {0}")]
    // Unauthorized(String),

    // #[default]
    // #[error("internal server err")]
    // InternalServerErr,
}
