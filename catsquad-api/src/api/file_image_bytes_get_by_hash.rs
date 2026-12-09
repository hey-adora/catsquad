use crate::{
    api::{post_image_bytes_get_by_hash::read_file_image, user_pfp_get_bytes::img_or_json_result},
    auth::SessionTokenV2,
    state::AppState,
};
use axum::{
    extract::{Path, State},
    http::StatusCode,
    response::IntoResponse,
};
use catsquad_db::DbFileImageGetByHashErr;
#[cfg(test)]
use catsquad_shared::Uuid;
use catsquad_shared::{FileImageBytesGetByHashErr, FileImageBytesGetByHashParams};

fn from_image_get_by_hash_err(value: DbFileImageGetByHashErr) -> FileImageBytesGetByHashErr {
    match value {
        DbFileImageGetByHashErr::NotFound => FileImageBytesGetByHashErr::FileNotFound,
        DbFileImageGetByHashErr::Unauthorized(err) => FileImageBytesGetByHashErr::Unauthorized(err),
        DbFileImageGetByHashErr::Db(_) => FileImageBytesGetByHashErr::InternalServerErr,
    }
}

fn status_code(result: &Result<(Vec<u8>, String), FileImageBytesGetByHashErr>) -> StatusCode {
    match result {
        Ok(_) => StatusCode::OK,
        Err(FileImageBytesGetByHashErr::FileNotFound) => StatusCode::NOT_FOUND,
        Err(FileImageBytesGetByHashErr::Unauthorized(_)) => StatusCode::UNAUTHORIZED,
        Err(FileImageBytesGetByHashErr::InternalServerErr) => StatusCode::INTERNAL_SERVER_ERROR,
    }
}

pub async fn read_direct_file_image(
    app: AppState,
    auth_session_token: SessionTokenV2,
    file_hash: i64,
    thumbnail: bool,
) -> impl IntoResponse {
    let inner = async || -> Result<(Vec<u8>, String), FileImageBytesGetByHashErr> {
        let image = app
            .db
            .file_image_get_by_hash(auth_session_token.into(), file_hash)
            .await
            .map_err(from_image_get_by_hash_err)?;

        let (bytes, file_extension) = read_file_image(&app, image, thumbnail)
            .await
            .map_err(|_| FileImageBytesGetByHashErr::InternalServerErr)?;

        Ok((bytes, file_extension))
    };

    let result = inner().await;
    let status_code = status_code(&result);
    img_or_json_result(result, status_code)
}

pub async fn file_image_bytes_get_by_hash(
    auth_session_token: SessionTokenV2,
    State(app): State<AppState>,
    Path(params): Path<FileImageBytesGetByHashParams>,
) -> impl IntoResponse {
    let file_hash = params.file_hash;

    read_direct_file_image(app, auth_session_token, file_hash, false).await
}

#[cfg(any(test, feature = "test_server"))]
mod test_utils {
    use crate::{TestServer, auth::create_auth_cookie_str};
    use axum::http::header;
    use catsquad_shared::{self as cs, Uuid, uuid_to_str};

    impl TestServer {
        pub async fn file_image_bytes_get_by_hash(
            &self,
            file_hash: i64,
            session_token: Uuid,
        ) -> Result<Vec<u8>, cs::FileImageBytesGetByHashErr> {
            self.client
                .file_image_bytes_get_by_hash(file_hash)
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
pub async fn file_image_test_setup(
    server: &crate::TestServer,
    session_token: Uuid,
    mut callback: impl AsyncFnMut(i64, Uuid) -> Result<Vec<u8>, FileImageBytesGetByHashErr>,
) {
    use catsquad_log::init_log;

    init_log();

    let input1_img = server.create_img_input(0).await;

    // assert errors
    {
        use catsquad_shared::UUID_ZERO;

        let result = callback(input1_img.hash, UUID_ZERO).await;

        assert!(matches!(
            result,
            Err(FileImageBytesGetByHashErr::Unauthorized(_))
        ));

        let result = callback(input1_img.hash, session_token).await;

        assert!(matches!(
            result,
            Err(FileImageBytesGetByHashErr::Unauthorized(_))
        ));

        server.admin("prime").await;

        let result = callback(input1_img.hash, session_token).await;

        assert!(matches!(
            result,
            Err(FileImageBytesGetByHashErr::FileNotFound)
        ));
    }

    // assert sucess
    {
        server
            .user_update_pfp(&[input1_img.saved_path.to_str().unwrap()], session_token)
            .await
            .unwrap();

        // TODO maybe assert full bytes? or nah? check other file_image related tests
        let bytes = callback(input1_img.hash, session_token).await.unwrap();

        assert_eq!(bytes.len(), input1_img.size as usize);
    }
}

#[cfg(test)]
#[tokio::test]
async fn test_api_file_image_bytes_by_hash() {
    let server = crate::TestServer::new(0, "test_api_file_image_bytes_by_hash").await;

    let (_user1, session_key1) = server
        .user_add_full("prime", "prime@heyadora.com", "1234567890111GGd11$")
        .await;

    file_image_test_setup(&server, session_key1, async |hash, token| {
        server.file_image_bytes_get_by_hash(hash, token).await
    })
    .await;
}
