use crate::{FileImageState, Order};

pub const LINK_API_IMAGE_SEARCH: &str = "/api/file/image/search";

pub fn link_relative_file_image_search() -> String {
    format!("/api/file/image/search")
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize, PartialEq)]
pub struct ImageSearchParams {
    // pub time: Option<u64>,
    pub search_query: Option<String>,
    pub state: Option<String>,
    pub order: Option<Order>,
    // pub limit: Option<usize>,
    // pub offset: Option<usize>,
    // // pub search_fields: Option<UserSearchFields>,
    // pub search_field_username: Option<bool>,
    // pub search_field_email: Option<bool>,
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

    #[error("bad request {0}")]
    BadRequest(String),

    #[error("unauthorized")]
    Unauthorized(String),
}
