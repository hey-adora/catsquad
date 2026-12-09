use crate::FileImageState;

pub const LINK_API_IMAGE_SEARCH: &str = "/api/file/image/search";

pub fn link_relative_file_image_search() -> String {
    format!("/api/file/image/search")
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize, PartialEq)]
pub struct FileImageSearch {
    pub hash: i64,
    pub state: FileImageState,
}

#[derive(
    Default, thiserror::Error, Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize,
)]
pub enum FileImageSearchErr {
    #[default]
    #[error("internal server errr")]
    InternalServerErr,

    #[error("unauthorized")]
    Unauthorized(String),
}
