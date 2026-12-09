pub const LINK_API_FILE_THUMBNAIL_BYTES_GET_BY_HASH: &str = "/api/file/image/{file_hash}/thumbnail";

pub fn link_relative_file_thumbnail_bytes_get_by_hash(file_hash: i64) -> String {
    format!("/api/file/image/{}/thumbnail", file_hash)
}

#[derive(Clone, serde::Deserialize, serde::Serialize)]
pub struct FileThumbnailBytesGetByHashParams {
    pub file_hash: i64,
}
