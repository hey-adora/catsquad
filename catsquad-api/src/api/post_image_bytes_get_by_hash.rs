use crate::{
    api::user_pfp_get_bytes::img_or_json_result,
    auth::SessionTokenV2,
    process_images::{storage_file_path, thumbnail_file_path},
    state::AppState,
};
use axum::{
    extract::{Path, State},
    http::StatusCode,
    response::IntoResponse,
};
use catsquad_db::{DbFileImage, DbPostImageGetByHashErr};
use catsquad_log::prelude::*;
use catsquad_shared::{
    FILE_IMAGE_THUMBNAIL_EXTENSION, PostImageBytesGetByHashErr, PostImageBytesGetByHashParams,
    i64_to_str,
};
use std::path::PathBuf;
use tokio::fs;

fn from_post_image_get_by_hash_err(value: DbPostImageGetByHashErr) -> PostImageBytesGetByHashErr {
    match value {
        DbPostImageGetByHashErr::NotFound => PostImageBytesGetByHashErr::FileNotFound,
        DbPostImageGetByHashErr::Unauthorized(err) => PostImageBytesGetByHashErr::Unauthorized(err),
        DbPostImageGetByHashErr::Db(_) => PostImageBytesGetByHashErr::InternalServerErr,
        DbPostImageGetByHashErr::InternalServerError => {
            PostImageBytesGetByHashErr::InternalServerErr
        }
    }
}

fn status_code(result: &Result<(Vec<u8>, String), PostImageBytesGetByHashErr>) -> StatusCode {
    match result {
        Ok(_) => StatusCode::OK,
        Err(PostImageBytesGetByHashErr::FileNotFound) => StatusCode::NOT_FOUND,
        Err(PostImageBytesGetByHashErr::Unauthorized(_)) => StatusCode::UNAUTHORIZED,
        Err(PostImageBytesGetByHashErr::InternalServerErr) => StatusCode::INTERNAL_SERVER_ERROR,
    }
}

#[derive(thiserror::Error, Debug)]
pub enum ReadFileImageErr {
    #[error("file not found {path:?}")]
    NotFound { path: PathBuf },

    #[error(transparent)]
    Io(#[from] std::io::Error),
}

pub async fn read_file_image(
    app: &AppState,
    image: DbFileImage,
    thumbnail: bool,
) -> Result<(Vec<u8>, String), ReadFileImageErr> {
    // TODO OPTIMIZE THIS BULLSH*T

    let storage_path = app.get_storage_path().await;
    let hash_str = i64_to_str(image.hash);

    let (file_extension, path) = if thumbnail {
        let extension = FILE_IMAGE_THUMBNAIL_EXTENSION.to_string();
        let path = thumbnail_file_path(storage_path, hash_str);

        (extension, path)
    } else {
        let extension = image.extension;
        let path = storage_file_path(storage_path, hash_str, &extension);
        (extension, path)
    };

    trace!("read_file_image {path:?}");

    let bytes = fs::read(&path).await.map_err(|err| match err.kind() {
        std::io::ErrorKind::NotFound => ReadFileImageErr::NotFound { path },
        _ => {
            error!("{err:?}");
            ReadFileImageErr::Io(err)
        }
    })?;

    Ok((bytes, file_extension))
}

pub async fn read_post_file_image(
    app: AppState,
    auth_session_token: SessionTokenV2,
    post_id: i64,
    file_hash: i64,
    thumbnail: bool,
) -> impl IntoResponse {
    let inner = async || -> Result<(Vec<u8>, String), PostImageBytesGetByHashErr> {
        let image = app
            .db
            .post_image_get_by_hash(auth_session_token.into(), post_id, file_hash)
            .await
            .map_err(from_post_image_get_by_hash_err)?;

        let (bytes, file_extension) =
            read_file_image(&app, image, thumbnail)
                .await
                .map_err(|err| match err {
                    ReadFileImageErr::NotFound { .. } => PostImageBytesGetByHashErr::FileNotFound,
                    ReadFileImageErr::Io(_) => PostImageBytesGetByHashErr::InternalServerErr,
                })?;

        Ok((bytes, file_extension))
    };

    let result = inner().await;
    let status_code = status_code(&result);
    img_or_json_result(result, status_code)
}

pub async fn post_file_bytes_get_by_hash(
    auth_session_token: SessionTokenV2,
    State(app): State<AppState>,
    Path(params): Path<PostImageBytesGetByHashParams>,
) -> impl IntoResponse {
    //TODO optimize this nonsense, simplify db query
    //the string manipulation at the end is -100000% performance

    let post_id = params.post_id;
    let file_hash = params.file_hash;

    read_post_file_image(app, auth_session_token, post_id, file_hash, false).await
}

#[cfg(test)]
mod test_utils {
    use crate::{TestServer, auth::create_auth_cookie_str};
    use axum::http::header;
    use catsquad_shared::{self as cs, Uuid, uuid_to_str};

    impl TestServer {
        pub async fn post_image_bytes_get_by_hash(
            &self,
            post_id: i64,
            file_hash: i64,
            session_token: Uuid,
        ) -> Result<Vec<u8>, cs::PostImageBytesGetByHashErr> {
            self.client
                .post_file_bytes_get_by_hash(post_id, file_hash)
                .header_add(
                    header::COOKIE,
                    create_auth_cookie_str(uuid_to_str(session_token)),
                )
                .send()
                .await
                .into_bytes()
                .await
        }
    }
}

#[cfg(test)]
#[tokio::test]
async fn test_api_post_image_bytes_by_hash() {
    use crate::get_file_hash_for_testing_by_path;
    use catsquad_shared::PostState;
    use catsquad_shared::UUID_ZERO;

    init_log();
    let server = crate::TestServer::new(0, "test_api_post_image_bytes_by_hash").await;

    let (_user1, session_key1) = server
        .user_add_full("prime", "prime@heyadora.com", "1234567890111GGd11$")
        .await;

    let post1 = server
        .post_add("title", "description1", "tags1", session_key1.clone())
        .await
        .unwrap();

    let file_hash = get_file_hash_for_testing_by_path("../assets/favicon.ico").await;

    // assert error
    {
        let result = server
            .post_image_bytes_get_by_hash(post1.id, file_hash, session_key1)
            .await;

        assert!(matches!(
            result,
            Err(PostImageBytesGetByHashErr::FileNotFound)
        ));

        server
            .post_update_state(post1.id, PostState::Active, session_key1)
            .await
            .unwrap();

        let result = server
            .post_image_bytes_get_by_hash(post1.id, file_hash, session_key1)
            .await;
        assert!(matches!(
            result,
            Err(PostImageBytesGetByHashErr::FileNotFound)
        ));

        let _result = server
            .post_update_image_add(post1.id, &["../assets/favicon.ico"], session_key1)
            .await
            .unwrap();

        let result = server
            .post_image_bytes_get_by_hash(post1.id, file_hash, UUID_ZERO)
            .await;

        trace!("result {result:?}");

        assert!(matches!(
            result,
            Err(PostImageBytesGetByHashErr::Unauthorized(_))
        ));
    }

    // assert success
    {
        let result = server
            .post_image_bytes_get_by_hash(post1.id, file_hash, session_key1)
            .await;

        assert!(matches!(result, Ok(_)));
    }
}
