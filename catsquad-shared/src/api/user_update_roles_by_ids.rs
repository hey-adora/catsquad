use crate::RoleValue;
use std::fmt::Display;

// pub const LINK_API_ROLE_UPDATE_VALUE: &str = "/api/role/{role_id}";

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
    pub role_ids: Vec<i64>,
}

#[derive(
    Default, Clone, Debug, serde::Serialize, serde::Deserialize, PartialEq, thiserror::Error,
)]
pub enum UserUpdateRolesByIdsErr {
    #[error("duplicate role values")]
    DuplicateValue,

    #[error("role not found")]
    NotFound,

    #[error("bad request {0}")]
    BadRequest(String),

    #[error("unauthorized {0}")]
    Unauthorized(String),

    #[default]
    #[error("internal server err")]
    InternalServer,
}
