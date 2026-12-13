use crate::ToForm;
use catsquad_log::prelude::*;

pub const LINK_API_IMAGE_SEARCH_PAGINATION: &str = "/api/file/image/search/pagination";

pub fn link_relative_file_image_search_pagination(
    params: FileImageSearchPaginationParams,
) -> String {
    format!(
        "/api/file/image/search/pagination?{}",
        params
            .to_form()
            .inspect_err(|err| error!("{} {:#?}", err, params))
            .unwrap()
    )
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize, PartialEq)]
pub struct FileImageSearchPaginationParams {
    // pub time: Option<u64>,
    pub search_query: Option<String>,
    pub state: Option<String>,
    // pub order: Option<Order>,
    // pub limit: Option<usize>,
    // pub offset: Option<usize>,
    // // pub search_fields: Option<UserSearchFields>,
    // pub search_field_username: Option<bool>,
    // pub search_field_email: Option<bool>,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize, PartialEq)]
pub struct FileImageSearchPaginationRes {
    pub total_count: usize,
}

#[derive(
    Default, thiserror::Error, Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize,
)]
pub enum FileImageSearchPaginationErr {
    #[default]
    #[error("internal server errr")]
    InternalServerErr,

    #[error("bad request {0}")]
    BadRequest(String),

    #[error("unauthorized")]
    Unauthorized(String),
}
