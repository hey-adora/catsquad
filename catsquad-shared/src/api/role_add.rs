use catsquad_log::prelude::*;
use std::fmt::Display;

use anyhow::anyhow;

use crate::SessionTokenKind;

/// also used in /shared/src/api/role_remove.rs
/// also used in /shared/src/api/role_update_value.rs
pub const LINK_API_ROLE: &str = "/api/role/{role_name}";

pub const ROLE_VALUE_PERMISSION_ROLE_ADD: &'static str = "permission_role_add";
pub const ROLE_VALUE_PERMISSION_ROLE_REMOVE: &'static str = "permission_role_remove";
pub const ROLE_VALUE_PERMISSION_ROLE_ORD: &'static str = "permission_role_ord";
pub const ROLE_VALUE_PERMISSION_ROLE_UPDATE_VALUE: &'static str = "permission_role_update_value";
pub const ROLE_VALUE_PERMISSION_USER_SEARCH: &'static str = "permission_user_search";
pub const ROLE_VALUE_PERMISSION_USER_UPDATE_STATE: &'static str = "permission_user_update_state";
pub const ROLE_VALUE_PERMISSION_USER_REMOVE_BY_USERNAMES: &'static str =
    "permission_user_remove_by_usernames";
pub const ROLE_VALUE_PERMISSION_SEE_HIDDEN: &'static str = "permission_see_hidden";
pub const ROLE_VALUE_PERMISSION_SEE_POST_CONTROLS: &'static str = "permission_see_post_controls";
pub const ROLE_VALUE_PERMISSION_SEE_ADMIN_CONTROLS: &'static str = "permission_see_admin_controls";
pub const ROLE_VALUE_PERMISSION_IMAGE_SEARCH: &'static str = "permission_image_search";
pub const ROLE_VALUE_PERMISSION_IMAGE_DIRECT_ACCESS: &'static str =
    "permission_image_direct_access";
pub const ROLE_VALUE_PERMISSION_IMAGE_UPDATE_STATE: &'static str = "permission_image_update_state";
pub const ROLE_VALUE_PERMISSION_IMAGE_REMOVE: &'static str = "permission_image_remove";
pub const ROLE_VALUE_PERMISSION_NSFW_DETECTOR_UPDATE_THRESHOLDS: &'static str =
    "permission_nsfw_detector_update_thresholds";
pub const ROLE_VALUE_PERMISSION_NSFW_DETECTOR_GET_THRESHOLDS: &'static str =
    "permission_nsfw_detector_get_thresholds";
pub const ROLE_VALUE_PERMISSION_POST_REMOVE_ANY: &'static str = "permission_post_remove_any";
pub const ROLE_VALUE_PERMISSION_POST_IMAGE_REMOVE_ANY: &'static str =
    "permission_post_image_remove_any";

pub const ROLES_ALL: [RoleValue; 18] = [
    RoleValue::PermissionRoleAdd,
    RoleValue::PermissionRoleRemove,
    RoleValue::PermissionRoleOrd,
    RoleValue::PermissionRoleUpdateValue,
    RoleValue::PermissionSeeAdminControls,
    RoleValue::PermissionSeeHidden,
    RoleValue::PermissionSeePostControls,
    RoleValue::PermissionUserRemoveByUsername,
    RoleValue::PermissionUserSearch,
    RoleValue::PermissionUserUserUpdateState,
    RoleValue::PermissionImageSearch,
    RoleValue::PermissionImageDirectAccess,
    RoleValue::PermissionImageUpdateState,
    RoleValue::PermissionImageRemove,
    RoleValue::PermissionNsfwDetectorUpdateThresholds,
    RoleValue::PermissionNsfwDetectorGetThresholds,
    RoleValue::PermissionPostRemoveAny,
    RoleValue::PermissionPostImageRemoveAny,
];

pub fn link_relative_role_add(role_name: impl Display) -> String {
    format!("/api/role/{role_name}")
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize, PartialEq)]
pub struct RoleRes {
    pub id: i64,
    pub name: String,
    pub values: Vec<String>,
}

#[derive(
    Copy, Clone, Debug, serde::Serialize, serde::Deserialize, PartialEq, Eq, PartialOrd, Ord,
)]
pub enum RoleValue {
    PermissionRoleAdd,
    PermissionRoleRemove,
    PermissionRoleOrd,
    PermissionRoleUpdateValue,
    PermissionSeeAdminControls,
    PermissionSeeHidden,
    PermissionSeePostControls,
    PermissionUserRemoveByUsername,
    PermissionUserSearch,
    PermissionUserUserUpdateState,
    PermissionImageSearch,
    PermissionImageDirectAccess,
    PermissionImageUpdateState,
    PermissionImageRemove, // TODO rename to ImageRemoveAny
    PermissionNsfwDetectorUpdateThresholds,
    PermissionNsfwDetectorGetThresholds,
    PermissionPostRemoveAny,
    PermissionPostImageRemoveAny,
}

impl RoleValue {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::PermissionRoleAdd => ROLE_VALUE_PERMISSION_ROLE_ADD,
            Self::PermissionRoleRemove => ROLE_VALUE_PERMISSION_ROLE_REMOVE,
            Self::PermissionRoleOrd => ROLE_VALUE_PERMISSION_ROLE_ORD,
            Self::PermissionRoleUpdateValue => ROLE_VALUE_PERMISSION_ROLE_UPDATE_VALUE,
            Self::PermissionUserSearch => ROLE_VALUE_PERMISSION_USER_SEARCH,
            Self::PermissionUserUserUpdateState => ROLE_VALUE_PERMISSION_USER_UPDATE_STATE,
            Self::PermissionUserRemoveByUsername => ROLE_VALUE_PERMISSION_USER_REMOVE_BY_USERNAMES,
            Self::PermissionSeeHidden => ROLE_VALUE_PERMISSION_SEE_HIDDEN,
            Self::PermissionSeePostControls => ROLE_VALUE_PERMISSION_SEE_POST_CONTROLS,
            Self::PermissionSeeAdminControls => ROLE_VALUE_PERMISSION_SEE_ADMIN_CONTROLS,
            Self::PermissionImageSearch => ROLE_VALUE_PERMISSION_IMAGE_SEARCH,
            Self::PermissionImageDirectAccess => ROLE_VALUE_PERMISSION_IMAGE_DIRECT_ACCESS,
            Self::PermissionImageUpdateState => ROLE_VALUE_PERMISSION_IMAGE_UPDATE_STATE,
            Self::PermissionImageRemove => ROLE_VALUE_PERMISSION_IMAGE_REMOVE,
            Self::PermissionNsfwDetectorUpdateThresholds => {
                ROLE_VALUE_PERMISSION_NSFW_DETECTOR_UPDATE_THRESHOLDS
            }
            Self::PermissionNsfwDetectorGetThresholds => {
                ROLE_VALUE_PERMISSION_NSFW_DETECTOR_GET_THRESHOLDS
            }
            Self::PermissionPostRemoveAny => ROLE_VALUE_PERMISSION_POST_REMOVE_ANY,
            Self::PermissionPostImageRemoveAny => ROLE_VALUE_PERMISSION_POST_IMAGE_REMOVE_ANY,
        }
    }
}

impl TryFrom<&str> for RoleValue {
    type Error = anyhow::Error;

    fn try_from(value: &str) -> Result<Self, Self::Error> {
        let result = match value {
            ROLE_VALUE_PERMISSION_ROLE_ADD => Self::PermissionRoleAdd,
            ROLE_VALUE_PERMISSION_ROLE_REMOVE => Self::PermissionRoleRemove,
            ROLE_VALUE_PERMISSION_ROLE_ORD => Self::PermissionRoleOrd,
            ROLE_VALUE_PERMISSION_ROLE_UPDATE_VALUE => Self::PermissionRoleUpdateValue,
            ROLE_VALUE_PERMISSION_USER_SEARCH => Self::PermissionUserSearch,
            ROLE_VALUE_PERMISSION_USER_UPDATE_STATE => Self::PermissionUserUserUpdateState,
            ROLE_VALUE_PERMISSION_USER_REMOVE_BY_USERNAMES => Self::PermissionUserRemoveByUsername,
            ROLE_VALUE_PERMISSION_SEE_HIDDEN => Self::PermissionSeeHidden,
            ROLE_VALUE_PERMISSION_SEE_POST_CONTROLS => Self::PermissionSeePostControls,
            ROLE_VALUE_PERMISSION_SEE_ADMIN_CONTROLS => Self::PermissionSeeAdminControls,
            ROLE_VALUE_PERMISSION_IMAGE_SEARCH => Self::PermissionImageSearch,
            ROLE_VALUE_PERMISSION_IMAGE_DIRECT_ACCESS => Self::PermissionImageDirectAccess,
            ROLE_VALUE_PERMISSION_IMAGE_UPDATE_STATE => Self::PermissionImageUpdateState,
            ROLE_VALUE_PERMISSION_IMAGE_REMOVE => Self::PermissionImageRemove,
            ROLE_VALUE_PERMISSION_NSFW_DETECTOR_UPDATE_THRESHOLDS => {
                Self::PermissionNsfwDetectorUpdateThresholds
            }
            ROLE_VALUE_PERMISSION_NSFW_DETECTOR_GET_THRESHOLDS => {
                Self::PermissionNsfwDetectorGetThresholds
            }
            ROLE_VALUE_PERMISSION_POST_REMOVE_ANY => Self::PermissionPostRemoveAny,
            ROLE_VALUE_PERMISSION_POST_IMAGE_REMOVE_ANY => Self::PermissionPostImageRemoveAny,
            _ => return Err(anyhow!("invalid value \"{value}\"")),
        };

        Ok(result)
    }
}

pub fn contains_perms<T1, T2>(expected_perms: &[T1], perms: &[T2]) -> bool
where
    T1: TryInto<RoleValue> + Clone,
    T2: TryInto<RoleValue> + Clone,
{
    expected_perms.iter().all(|expected_perm| {
        let Ok(expected_perm): Result<RoleValue, T1::Error> = expected_perm.clone().try_into()
        else {
            debug!("invalid expected");
            return false;
        };

        perms.iter().any(|perm| {
            let Ok(perm): Result<RoleValue, T2::Error> = perm.clone().try_into() else {
                debug!("invalid value");
                return false;
            };
            trace!(
                "expected {expected_perm} == {perm} = {}",
                expected_perm == perm
            );
            perm == expected_perm
        })
    })
}

pub fn contains_perms_or_is_root<T1, T2>(
    session_token_kind: SessionTokenKind,
    expected_perms: &[T1],
    perms: &[T2],
) -> bool
where
    T1: TryInto<RoleValue> + Clone,
    T2: TryInto<RoleValue> + Clone,
{
    contains_perms(expected_perms, perms)
        || match session_token_kind {
            SessionTokenKind::None | SessionTokenKind::User(_) => false,
            SessionTokenKind::Root => true,
        }
}

#[test]
fn test_contains_roles() {
    init_log();

    assert!(contains_perms(
        &[
            RoleValue::PermissionRoleAdd,
            RoleValue::PermissionRoleRemove,
            RoleValue::PermissionUserSearch,
            RoleValue::PermissionUserRemoveByUsername,
        ],
        &[
            "permission_role_add",
            "permission_role_remove",
            "permission_user_search",
            "permission_user_remove_by_usernames"
        ],
    ));

    assert!(contains_perms(
        &[RoleValue::PermissionRoleAdd],
        &[RoleValue::PermissionRoleAdd],
    ));

    assert!(!contains_perms(
        &[RoleValue::PermissionRoleAdd],
        &[RoleValue::PermissionRoleRemove],
    ));

    assert!(contains_perms(
        &[RoleValue::PermissionRoleAdd],
        &[
            RoleValue::PermissionRoleRemove,
            RoleValue::PermissionRoleAdd
        ],
    ));

    assert!(!contains_perms(
        &[
            RoleValue::PermissionRoleAdd,
            RoleValue::PermissionUserSearch
        ],
        &[
            RoleValue::PermissionRoleRemove,
            RoleValue::PermissionRoleAdd
        ],
    ));

    assert!(contains_perms(
        &[
            RoleValue::PermissionRoleAdd,
            RoleValue::PermissionUserSearch
        ],
        &[
            RoleValue::PermissionRoleRemove,
            RoleValue::PermissionRoleAdd,
            RoleValue::PermissionUserSearch
        ],
    ));
}

pub fn role_extract_permission_role_remove(roles_values: &[String]) -> bool {
    roles_values
        .iter()
        .any(|v| v == RoleValue::PermissionRoleRemove.as_str())
}

pub fn role_extract_permission_user_search(roles_values: &[String]) -> bool {
    roles_values
        .iter()
        .any(|v| v == RoleValue::PermissionUserSearch.as_str())
}

impl From<RoleValue> for String {
    fn from(value: RoleValue) -> Self {
        value.to_string()
    }
}

impl TryFrom<String> for RoleValue {
    type Error = anyhow::Error;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        TryFrom::try_from(value.as_str())
    }
}

impl Display for RoleValue {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let text = self.as_str();
        write!(f, "{}", text)
    }
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize, PartialEq)]
pub struct RoleAddPrams {
    pub role_name: String,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize, PartialEq)]
pub struct RoleAddReq {
    #[serde(
        serialize_with = "crate::serde_from_role_value",
        deserialize_with = "crate::serde_to_role_value"
    )]
    pub role_values: Vec<RoleValue>,
}

#[derive(
    Default, Clone, Debug, serde::Serialize, serde::Deserialize, PartialEq, thiserror::Error,
)]
pub enum RoleAddErr {
    #[error("duplicate role values")]
    DuplicateValue,

    #[error("bad request {0}")]
    BadRequest(String),

    #[error("unauthorized {0}")]
    Unauthorized(String),

    #[default]
    #[error("internal server err")]
    InternalServer,
}
