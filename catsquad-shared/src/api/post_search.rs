use crate::{FileImageState, Order, PostState, TimeRange, ToForm, UserState};
use catsquad_log::prelude::*;

pub const LINK_API_POST_SEARCH: &str = "/api/posts";

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize, PartialEq)]
pub struct PostSearchRes {
    pub id: i64,
    pub user_username: String,
    pub user_state: UserState,
    pub pfp_hash: i64,
    pub pfp_state: FileImageState,
    pub state: PostState,
    pub title: String,
    pub description: String,
    pub tags: String,
    pub liked: bool,
    pub likes: u32,
    pub image_state: FileImageState,
    pub image_width: u32,
    pub image_height: u32,
    pub image_extension: String,
    pub image_hash: i64,
    pub modified_at: u64,
    pub created_at: u64,
}

pub fn link_relative_post_search(params: PostSearchParams) -> String {
    format!(
        "{LINK_API_POST_SEARCH}?{}",
        params
            .to_form()
            .inspect_err(|err| error!("{} {:#?}", err, params))
            .unwrap()
    )
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize, PartialEq)]
pub struct PostSearchParams {
    pub tags: Option<String>,
    pub author_username: Option<String>,
    // #[serde(
    //     serialize_with = "serde_from_option_u128",
    //     deserialize_with = "serde_to_option_u128"
    // )]
    pub liked_by_username: Option<String>,
    pub followed_by_username: Option<String>,
    pub time: Option<u64>,
    pub range: Option<TimeRange>,
    pub order: Option<Order>,
    pub limit: Option<usize>,
}

impl Default for PostSearchParams {
    fn default() -> Self {
        Self {
            time: Some(0),
            range: Some(TimeRange::MoreOrEqual),
            order: Some(Order::ThreeTwoOne),
            limit: Some(50),
            liked_by_username: Some(String::new()),
            tags: Some(String::new()),
            author_username: Some(String::new()),
            followed_by_username: Some(String::new()),
        }
    }
}

#[derive(
    Default, Clone, Debug, serde::Serialize, serde::Deserialize, PartialEq, thiserror::Error,
)]
pub enum PostSearchErr {
    #[error("unauthorized {0}")]
    Unauthorized(String),

    #[default]
    #[error("internal server err")]
    InternalServer,
}
