use crate::RoleValue;
use std::fmt::Display;

pub const LINK_API_USER_UPDATE_ROLES_BY_IDS: &str = "/api/user/{username}/roles/ids";

pub fn link_relative_user_update_roles_by_ids(username: impl Display) -> String {
    format!("/api/user/{username}/roles/ids")
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize, PartialEq)]
pub struct UserUpdateRolesByIdsParams {
    pub username: String,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize, PartialEq)]
pub struct UserUpdateRolesByIdsReq {
    #[serde(
        serialize_with = "crate::serde_from_i64_vec",
        deserialize_with = "crate::serde_to_i64_vec"
    )]
    pub roles_ids: Vec<i64>,
}

#[derive(
    Default, Clone, Debug, serde::Serialize, serde::Deserialize, PartialEq, thiserror::Error,
)]
pub enum UserUpdateRolesByIdsErr {
    #[error("duplicate role ids in {roles_ids:?}")]
    DuplicateIds { roles_ids: Vec<i64> },

    #[error("not all role ids found in {roles_ids:?}")]
    RoleNotFound { roles_ids: Vec<i64> },

    #[error("user \"{username}\" not found")]
    UserNotFound { username: String },

    #[error("bad request {0}")]
    BadRequest(String),

    #[error("unauthorized {0}")]
    Unauthorized(String),

    #[default]
    #[error("internal server err")]
    InternalServer,
}
