use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
    response::IntoResponse,
};
use catsquad_db::{DbFileImage, DbFileImageGetByHashErr};
use catsquad_shared::{
    FileImageGetStateByHashParams, FileImageGetStateByHashRes, FileImageStateGetByHashErr,
    SessionTokenKind,
};

use crate::state::AppState;

fn from_file_image(value: DbFileImage) -> FileImageGetStateByHashRes {
    FileImageGetStateByHashRes { state: value.state }
}

fn from_file_image_get_by_hash_err(value: DbFileImageGetByHashErr) -> FileImageStateGetByHashErr {
    match value {
        DbFileImageGetByHashErr::NotFound => FileImageStateGetByHashErr::FileNotFound,
        DbFileImageGetByHashErr::Unauthorized(_) => FileImageStateGetByHashErr::InternalServerErr,
        DbFileImageGetByHashErr::Db(_) => FileImageStateGetByHashErr::InternalServerErr,
    }
}

fn status_code(
    result: &Result<FileImageGetStateByHashRes, FileImageStateGetByHashErr>,
) -> StatusCode {
    match result {
        Ok(_) => StatusCode::OK,
        Err(FileImageStateGetByHashErr::FileNotFound) => StatusCode::NOT_FOUND,
        Err(FileImageStateGetByHashErr::InternalServerErr) => StatusCode::INTERNAL_SERVER_ERROR,
    }
}

pub async fn file_image_state_get_by_hash(
    State(app): State<AppState>,
    Path(params): Path<FileImageGetStateByHashParams>,
) -> impl IntoResponse {
    let file_hash = params.file_hash;

    let inner = async || -> Result<FileImageGetStateByHashRes, FileImageStateGetByHashErr> {
        // anyone can see an image state, so usnig root perms is fine here
        let image = app
            .db
            .file_image_get_by_hash(SessionTokenKind::Root, file_hash)
            .await
            .map_err(from_file_image_get_by_hash_err)?;

        Ok(from_file_image(image))
    };

    let result = inner().await;
    let status_code = status_code(&result);

    (status_code, Json(result))
}

#[cfg(test)]
mod test_utils {
    use crate::TestServer;
    use catsquad_shared::{self as cs};

    impl TestServer {
        pub async fn file_image_state_get_by_hash(
            &self,
            file_hash: i64,
        ) -> Result<cs::FileImageGetStateByHashRes, cs::FileImageStateGetByHashErr> {
            self.client
                .file_image_state_get_by_hash(file_hash)
                .send()
                .await
                .into_json()
                .await
        }
    }
}

#[cfg(test)]
#[tokio::test]
async fn test_api_file_image_state_by_hash() {
    use catsquad_log::init_log;
    use catsquad_shared::FileImageState;

    init_log();

    let server = crate::TestServer::new(0, "test_api_file_image_state_by_hash").await;

    let (_user1, session_token1) = server
        .user_add_full("prime", "prime@heyadora.com", "1234567890111GGd11$")
        .await;

    let post1 = server
        .post_add("title", "description1", "tags1", session_token1)
        .await
        .unwrap();

    let image = server
        .post_update_image_add(post1.id, &["../assets/favicon.ico"], session_token1)
        .await
        .unwrap();

    let file_hash = image.hash;

    let result = server
        .file_image_state_get_by_hash(file_hash)
        .await
        .unwrap();

    assert_eq!(result.state, FileImageState::default());
}
