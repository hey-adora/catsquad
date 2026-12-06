use std::fmt::Display;

use crate::{
    FileImage, FileImageState, MAX_POST_DESCRIPTION_LENGTH, MAX_POST_TAGS_LENGTH,
    MAX_POST_TITLE_LENGTH,
};
use anyhow::anyhow;
use catsquad_log::prelude::*;

pub const LINK_API_POST_ADD: &str = "/api/post";

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize, PartialEq)]
pub struct PostRes {
    pub id: i64,
    pub user_username: String,
    pub user_state: String,
    pub user_pfp_hash: i64,
    pub user_pfp_state: FileImageState,
    pub state: PostState,
    pub title: String,
    pub description: String,
    pub tags: String,
    pub followers: u32,
    pub followed: bool,
    pub liked: bool,
    pub likes_count: u32,
    pub images: Vec<FileImage>,
    pub modified_at: u64,
    pub created_at: u64,
}

// #[derive(Clone, Debug, serde::Serialize, serde::Deserialize, PartialEq)]
// pub struct PostRes {
//     pub id: i64,
//     // pub user: RedactedUserRes,
//     pub user_username: String,
//     pub state: PostState,
//     pub title: String,
//     pub description: String,
//     pub tags: String,
//     pub favorites: u32,
//     pub images_hashes: Vec<i64>,
//     pub images_status: Vec<bool>,
//     pub modified_at: u64,
//     pub created_at: u64,
// }

#[derive(Debug, Copy, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum PostState {
    Draft,
    Active,
    Hidden,
}

// never change this, requres database migration
pub const POST_STATE_DRAFT: &'static str = "draft";
pub const POST_STATE_ACTIVE: &'static str = "active";
pub const POST_STATE_HIDDEN: &'static str = "hidden";

pub const POST_STATE_HIDE_ON: &'static [&str] =
    &[PostState::Draft.as_str(), PostState::Draft.as_str()];
pub const POST_STATE_SHOW_ON: &'static [&str] = &[PostState::Active.as_str()];
pub const POST_STATE_ALL: &'static [&str] = &[
    PostState::Active.as_str(),
    PostState::Hidden.as_str(),
    PostState::Draft.as_str(),
];

impl PostState {
    pub const fn as_str(&self) -> &'static str {
        match self {
            PostState::Draft => POST_STATE_DRAFT,
            PostState::Active => POST_STATE_ACTIVE,
            PostState::Hidden => POST_STATE_HIDDEN,
        }
    }

    pub fn is_draft(&self) -> bool {
        *self == PostState::Draft
    }

    pub fn is_inactive(&self) -> bool {
        let self_str = self.as_str();
        POST_STATE_HIDE_ON.iter().any(|v| *v == self_str)
    }

    pub fn is_active(&self) -> bool {
        let self_str = self.as_str();
        POST_STATE_SHOW_ON.iter().any(|v| *v == self_str)
    }
}

impl PartialEq<&str> for PostState {
    fn eq(&self, other: &&str) -> bool {
        let other = *other;
        let Ok(other) = PostState::try_from(other) else {
            return false;
        };
        *self == other
    }
}

impl PartialEq<String> for PostState {
    fn eq(&self, other: &String) -> bool {
        let other = other.as_str();
        let Ok(other) = PostState::try_from(other) else {
            return false;
        };
        *self == other
    }
}

impl TryFrom<String> for PostState {
    type Error = anyhow::Error;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        let value = value.as_str();
        TryFrom::<&str>::try_from(value)
    }
}

impl TryFrom<&str> for PostState {
    type Error = anyhow::Error;

    fn try_from(value: &str) -> Result<Self, Self::Error> {
        match value {
            POST_STATE_DRAFT => Ok(Self::Draft),
            POST_STATE_ACTIVE => Ok(Self::Active),
            POST_STATE_HIDDEN => Ok(Self::Hidden),
            _ => Err(anyhow!("database has invalid state")),
        }
    }
}

impl Display for PostState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let s = match self {
            PostState::Draft => POST_STATE_DRAFT,
            PostState::Active => POST_STATE_ACTIVE,
            PostState::Hidden => POST_STATE_HIDDEN,
        };
        write!(f, "{}", s)
    }
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize, PartialEq)]
pub struct PostAddReq {
    pub title: String,
    pub description: String,
    pub tags: String,
}

#[derive(
    Default, Clone, Debug, serde::Serialize, serde::Deserialize, PartialEq, thiserror::Error,
)]
pub enum PostAddErr {
    #[error("failed to create dir {0}")]
    ServerDirCreationFailed(String),

    #[error("file system err {0}")]
    ServerFSErr(String),

    #[error("invalid tags {0}")]
    InvalidTags(String),

    #[error("invalid title {0}")]
    InvalidTitle(String),

    #[error("invalid description {0}")]
    InvalidDescription(String),

    #[error("unauthorized {0}")]
    Unauthorized(String),

    #[default]
    #[error("internal server err")]
    InternalServer,
    // #[error("img proccesing error {0:#?}")]
    // ServerImgErr(Vec<ServerErrImgMeta>),
    // #[error("email is invalid")]
    // InvalidEmail(String),

    // #[error("bad request {0}")]
    // BadRequest(String),
}

pub fn validate_post_tags<S: AsRef<str>>(tags: S) -> Result<(), String> {
    let mut errors = String::new();
    let input = tags.as_ref();

    if MAX_POST_TAGS_LENGTH < input.len() {
        errors += "tags max length is 2000 characters\n";
    }

    if errors.is_empty() {
        Ok(())
    } else {
        let _ = errors.pop();
        trace!("errors {errors}");
        Err(errors)
    }
}

#[test]
fn test_validate_post_tags() {
    use rand::distr::SampleString;

    assert!(validate_post_tags("").is_ok());
    assert!(validate_post_tags("www").is_ok());

    let tmp = rand::distr::Alphanumeric.sample_string(&mut rand::rng(), MAX_POST_TAGS_LENGTH);
    assert!(validate_post_tags(tmp).is_ok());

    let tmp = rand::distr::Alphanumeric.sample_string(&mut rand::rng(), MAX_POST_TAGS_LENGTH + 1);
    assert!(validate_post_tags(tmp).is_err());
}

pub fn validate_post_title<S: AsRef<str>>(title: S) -> Result<(), String> {
    let mut errors = String::new();
    let input = title.as_ref();

    if MAX_POST_TITLE_LENGTH < input.len() {
        errors += "max title length is 120 characters\n";
    }

    if errors.is_empty() {
        Ok(())
    } else {
        let _ = errors.pop();
        trace!("errors {errors}");
        Err(errors)
    }
}

#[test]
fn test_validate_post_title() {
    use rand::distr::SampleString;

    assert!(validate_post_title("").is_ok());
    assert!(validate_post_title("www").is_ok());

    let tmp = rand::distr::Alphanumeric.sample_string(&mut rand::rng(), MAX_POST_TITLE_LENGTH);
    assert!(validate_post_title(tmp).is_ok());

    let tmp = rand::distr::Alphanumeric.sample_string(&mut rand::rng(), MAX_POST_TITLE_LENGTH + 1);
    assert!(validate_post_title(tmp).is_err());
}

pub fn validate_post_description<S: AsRef<str>>(description: S) -> Result<(), String> {
    let mut errors = String::new();
    let input = description.as_ref();

    if input.len() > MAX_POST_DESCRIPTION_LENGTH {
        errors += "max description length is 2000 characters\n";
    }

    if errors.is_empty() {
        Ok(())
    } else {
        let _ = errors.pop();
        trace!("errors {errors}");
        Err(errors)
    }
}

#[test]
fn test_validate_post_description() {
    use rand::distr::SampleString;

    assert!(validate_post_description("").is_ok());
    assert!(validate_post_description("www").is_ok());

    let tmp =
        rand::distr::Alphanumeric.sample_string(&mut rand::rng(), MAX_POST_DESCRIPTION_LENGTH);
    assert!(validate_post_description(tmp).is_ok());

    let tmp =
        rand::distr::Alphanumeric.sample_string(&mut rand::rng(), MAX_POST_DESCRIPTION_LENGTH + 1);
    assert!(validate_post_description(tmp).is_err());
}

// #[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
// pub struct ServerErrImgMeta {
//     pub path: String,
//     pub err: ServerErrImg,
// }

// #[derive(thiserror::Error, Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
// pub enum ServerErrImg {
//     #[error("failed to read img metadata {0}")]
//     ServerImgMetadataReadFail(String),

//     #[error("unsupported format {0}")]
//     ServerImgUnsupportedFormat(String),

//     #[error("img decode failed {0}")]
//     ServerImgDecodeFailed(String),

//     #[error("failed to create img webp encoder {0}")]
//     ServerImgWebPEncoderCreationFailed(String),

//     #[error("failed to encode img as webp {0}")]
//     ServerImgWebPEncodingFailed(String),
// }
