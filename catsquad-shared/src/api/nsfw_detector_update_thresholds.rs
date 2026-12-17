use crate::{Uuid, u128_to_str, uuid_to_str};

pub const LINK_API_NSFW_DETECTOR_THRESHOLDS: &str = "/api/nsfw_detector/thresholds";

pub fn link_relative_nsfw_detector_thresholds() -> &'static str {
    LINK_API_NSFW_DETECTOR_THRESHOLDS
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize, PartialEq)]
pub struct NsfwDetectorUpdateThresholdsReq {
    pub nsfw_score: f32,
    pub sfw_score: f32,
}

#[derive(
    Default, Clone, Debug, serde::Serialize, serde::Deserialize, PartialEq, thiserror::Error,
)]
pub enum NsfwDetectorUpdateThresholdsErr {
    #[error("unauthorized {0}")]
    Unauthorized(String),

    #[error("bad request {0}")]
    BadRequest(String),

    #[default]
    #[error("internal server err")]
    InternalServerErr,
}
