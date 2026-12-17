#[derive(Clone, Debug, serde::Serialize, serde::Deserialize, PartialEq)]
pub struct NsfwDetectorGetThresholdsRes {
    pub nsfw_score: f32,
    pub sfw_score: f32,
}

#[derive(
    Default, Clone, Debug, serde::Serialize, serde::Deserialize, PartialEq, thiserror::Error,
)]
pub enum NsfwDetectorGetThresholdsErr {
    #[error("unauthorized {0}")]
    Unauthorized(String),

    #[error("bad request {0}")]
    BadRequest(String),

    #[default]
    #[error("internal server err")]
    InternalServerErr,
}
