#[derive(Clone, Debug, serde::Serialize, serde::Deserialize, PartialEq)]
pub struct FileImage {
    pub extension: String,
    pub hash: i64,
    pub state: FileImageState,
    pub size_bytes: u32,
    pub width: u32,
    pub height: u32,
}

#[derive(thiserror::Error, Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum FileImageAddErr {
    #[error("ffmpeg err {0}")]
    ReadingResolutionErr(String),

    #[error("invalid resolution {width}x{height}")]
    InvalidResolution { width: u32, height: u32 },

    #[error("io error {0}")]
    IoErr(String),

    #[error("stream error {0}")]
    StreamErr(String),

    #[error("file {image_name} is too big, max file size {max}, stopped upload at: {got}")]
    ImageTooBig {
        image_name: String,
        max: u32,
        got: u32,
    },

    #[error("file \"{0}\" must have extension in their name, such as .png")]
    ImageHasNoExtension(String),

    #[error("file extension {0} is not supported")]
    UnsupportedExtension(String),
}

pub const FILE_IMAGE_STATE_ERROR: [FileImageState; 1] = [FileImageState::ErrorNSFW];
pub const FILE_IMAGE_STATE_PROCESSING: [FileImageState; 2] =
    [FileImageState::Process, FileImageState::Scanning];
pub const FILE_IMAGE_STATE_ACTIVE: [FileImageState; 1] = [FileImageState::Active];
pub const FILE_IMAGE_STATE_HIDDEN: [FileImageState; 3] = [
    FileImageState::Process,
    FileImageState::Scanning,
    FileImageState::ErrorNSFW,
];
pub const FILE_IMAGE_STATE_ALL: [FileImageState; 4] = [
    FileImageState::Process,
    FileImageState::Scanning,
    FileImageState::Active,
    FileImageState::ErrorNSFW,
];

#[derive(Default, Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum FileImageState {
    #[default]
    Process,
    Scanning,
    Active,
    ErrorNSFW,
}

pub const IMAGE_STATE_PROCESS: &'static str = "process";
pub const IMAGE_STATE_SCANNING: &'static str = "scanning";
pub const IMAGE_STATE_ACTIVE: &'static str = "active";
pub const IMAGE_STATE_ERROR_NSFW: &'static str = "error_nsfw";

impl FileImageState {
    pub fn as_str(&self) -> &'static str {
        match self {
            FileImageState::Process => IMAGE_STATE_PROCESS,
            FileImageState::Scanning => IMAGE_STATE_SCANNING,
            FileImageState::Active => IMAGE_STATE_ACTIVE,
            FileImageState::ErrorNSFW => IMAGE_STATE_ERROR_NSFW,
        }
    }

    /// next step in the proccess
    pub fn next(self) -> Option<Self> {
        match self {
            Self::Process => Some(Self::Scanning),
            Self::Scanning => Some(Self::Active),
            Self::Active | Self::ErrorNSFW => None,
        }
    }

    pub fn is_processing(&self) -> bool {
        FILE_IMAGE_STATE_PROCESSING
            .into_iter()
            .any(|state| state == *self)
    }

    pub fn is_error(&self) -> bool {
        FILE_IMAGE_STATE_ERROR
            .into_iter()
            .any(|state| state == *self)
    }

    pub fn is_ok(&self) -> bool {
        !self.is_error()
    }

    pub fn is_active(&self) -> bool {
        FILE_IMAGE_STATE_ACTIVE
            .into_iter()
            .any(|state| state == *self)
    }

    pub fn is_hidden(&self) -> bool {
        FILE_IMAGE_STATE_HIDDEN
            .into_iter()
            .any(|state| state == *self)
    }
}

impl TryFrom<&str> for FileImageState {
    type Error = String;

    fn try_from(value: &str) -> Result<Self, Self::Error> {
        match value {
            IMAGE_STATE_PROCESS => Ok(FileImageState::Process),
            IMAGE_STATE_SCANNING => Ok(FileImageState::Scanning),
            IMAGE_STATE_ACTIVE => Ok(FileImageState::Active),
            IMAGE_STATE_ERROR_NSFW => Ok(FileImageState::ErrorNSFW),
            _ => Err(format!("invalid value '{value}'")),
        }
    }
}

impl TryFrom<String> for FileImageState {
    type Error = String;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        FileImageState::try_from(value.as_str())
    }
}
