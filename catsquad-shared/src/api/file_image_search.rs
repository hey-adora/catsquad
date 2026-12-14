use std::net::IpAddr;

use crate::{FileImageState, Order, ToForm};
use catsquad_log::prelude::*;

pub const LINK_API_IMAGE_SEARCH: &str = "/api/file/image/search";

pub fn link_relative_file_image_search(params: FileImageSearchParams) -> String {
    format!(
        "/api/file/image/search?{}",
        params
            .to_form()
            .inspect_err(|err| error!("{} {:#?}", err, params))
            .unwrap()
    )
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize, PartialEq)]
pub struct FileImageSearchParams {
    // pub time: Option<u64>,
    pub search_query: Option<String>,
    pub state: Option<String>,
    pub order: Option<Order>,
    pub limit: Option<usize>,
    pub offset: Option<usize>,
    // // pub search_fields: Option<UserSearchFields>,
    // pub search_field_username: Option<bool>,
    // pub search_field_email: Option<bool>,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize, PartialEq)]
pub struct FileImageSearchRes {
    pub ips: Vec<IpAddr>,
    pub usernames: Vec<String>,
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
