use anyhow::anyhow;

pub mod comment_add;
pub mod comment_remove;
pub mod comment_search;
pub mod comment_update_text;
pub mod confirm_token_password_change_add;
pub mod confirm_token_user_remove_add;
pub mod email_change_add;
pub mod email_change_get_by_id;
pub mod email_change_resend;
pub mod email_change_update_cancel;
pub mod email_change_update_current_confirm;
pub mod email_change_update_finish;
pub mod email_change_update_new_add;
pub mod email_change_update_new_confirm;
pub mod file_image;
pub mod file_image_bytes_get_by_hash;
pub mod file_image_remove;
pub mod file_image_search;
pub mod file_image_search_pagination;
pub mod file_image_update_state;
pub mod file_thumbnail_get_by_hash;
pub mod follow_add;
pub mod follow_remove;
pub mod invite_add;
pub mod invite_get_by_key;
pub mod nsfw_detector_get_thresholds;
pub mod nsfw_detector_update_thresholds;
pub mod post_add;
pub mod post_get_by_key;
pub mod post_image_bytes_get_by_hash;
pub mod post_image_state_get_by_hash;
pub mod post_like_add;
pub mod post_like_get_post;
pub mod post_like_remove;
pub mod post_remove;
pub mod post_search;
pub mod post_thumbnail_bytes_get_by_hash;
pub mod post_update_description;
pub mod post_update_image_add;
pub mod post_update_image_ord;
pub mod post_update_image_remove;
pub mod post_update_state;
pub mod post_update_tags;
pub mod post_update_title;
pub mod role_add;
pub mod role_get_all;
pub mod role_remove;
pub mod role_update_value;
pub mod session_add;
pub mod session_remove;
pub mod test_backdoor_email_sent_get_all;
pub mod user_add;
pub mod user_get_by_session_key;
pub mod user_get_by_username;
pub mod user_pagination;
pub mod user_pfp_get_bytes;
pub mod user_remove_by_token;
pub mod user_remove_by_usernames;
pub mod user_search;
pub mod user_update_aboutme;
pub mod user_update_password_by_token;
pub mod user_update_pfp;
pub mod user_update_roles_by_ids;
pub mod user_update_state;
pub mod user_update_support;
pub mod user_update_username;
// pub mod invite_get_email_by_key;

pub trait ToForm {
    fn to_form(&self) -> Result<String, anyhow::Error>;
}

impl<T: serde::Serialize> ToForm for T {
    fn to_form(&self) -> Result<String, anyhow::Error> {
        to_form(self)
    }
}

pub fn to_form(data: impl serde::Serialize) -> Result<String, anyhow::Error> {
    serde_urlencoded::to_string(data).map_err(|v| v.into())
}

#[derive(
    Debug,
    Default,
    Clone,
    PartialEq,
    PartialOrd,
    serde::Serialize,
    serde::Deserialize,
    strum::EnumString,
    strum::Display,
    strum::EnumIter,
    strum::EnumIs,
)]
pub enum TimeRange {
    #[default]
    None,
    Less,
    LessOrEqual,
    More,
    MoreOrEqual,
}

impl From<u8> for TimeRange {
    fn from(value: u8) -> Self {
        match value {
            0 => TimeRange::None,
            1 => TimeRange::Less,
            2 => TimeRange::LessOrEqual,
            3 => TimeRange::More,
            4 => TimeRange::MoreOrEqual,
            v => panic!("invalid range {v}, valid: 0,1,2,3,4"),
        }
    }
}

#[derive(
    Debug,
    Default,
    Clone,
    PartialEq,
    PartialOrd,
    serde::Serialize,
    serde::Deserialize,
    // strum::EnumString,
    strum::Display,
    strum::EnumIter,
    strum::EnumIs,
)]
pub enum Order {
    #[default]
    OneTwoThree,
    ThreeTwoOne,
}

impl From<bool> for Order {
    fn from(value: bool) -> Self {
        match value {
            false => Self::OneTwoThree,
            true => Self::ThreeTwoOne,
        }
    }
}

impl TryFrom<&str> for Order {
    type Error = anyhow::Error;

    fn try_from(value: &str) -> Result<Self, Self::Error> {
        match value {
            "asc" | "ascending" => Ok(Self::OneTwoThree),
            "desc" | "des" | "descending" => Ok(Self::ThreeTwoOne),
            _ => Err(anyhow!("invalid")),
        }
    }
}
// #[derive(Clone, Copy, Debug, serde::Serialize, serde::Deserialize, PartialEq)]
// pub enum Method {
//     Get,
//     Post,
// }
