use crate::{auth::SessionTokenV2, state::AppState};
use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
    response::IntoResponse,
};
use catsquad_db::DbFileImageRemoveErr;
use catsquad_shared::{FileImageRemoveErr, FileImageRemoveParams};

fn from_image_remove_err(value: DbFileImageRemoveErr) -> FileImageRemoveErr {
    match value {
        DbFileImageRemoveErr::FileNotFound => FileImageRemoveErr::FileNotFound,
        DbFileImageRemoveErr::InternalError(_) => FileImageRemoveErr::InternalServerErr,
        DbFileImageRemoveErr::Unauthorized(err) => FileImageRemoveErr::Unauthorized(err),
        DbFileImageRemoveErr::Db(_) => FileImageRemoveErr::InternalServerErr,
    }
}

fn status_code(result: &Result<(), FileImageRemoveErr>) -> StatusCode {
    match result {
        Ok(_) => StatusCode::OK,
        Err(FileImageRemoveErr::FileNotFound) => StatusCode::NOT_FOUND,
        Err(FileImageRemoveErr::Unauthorized(_)) => StatusCode::UNAUTHORIZED,
        Err(FileImageRemoveErr::InternalServerErr) => StatusCode::INTERNAL_SERVER_ERROR,
    }
}

pub async fn file_image_remove(
    auth_session_token: SessionTokenV2,
    State(app): State<AppState>,
    Path(params): Path<FileImageRemoveParams>,
) -> impl IntoResponse {
    let time = app.get_time_micro();
    let file_hash = params.file_hash;

    let inner = async || -> Result<(), FileImageRemoveErr> {
        app.db
            .file_image_remove(auth_session_token.into(), time, file_hash)
            .await
            .map_err(from_image_remove_err)?;

        Ok(())
    };

    let result = inner().await;
    let status_code = status_code(&result);

    (status_code, Json(result))
}

#[cfg(any(test, feature = "test_server"))]
mod test_utils {
    use crate::{TestServer, auth::create_auth_cookie_str};
    use axum::http::header;
    use catsquad_shared::{self as cs, Uuid, uuid_to_str};

    impl TestServer {
        pub async fn file_image_remove(
            &self,
            file_hash: i64,
            session_token: Uuid,
        ) -> Result<(), cs::FileImageRemoveErr> {
            self.client
                .file_image_remove(file_hash)
                .header_add(
                    header::COOKIE,
                    create_auth_cookie_str(uuid_to_str(session_token)),
                )
                .send()
                .await
                .into_json()
                .await
        }
    }
}

#[cfg(test)]
#[tokio::test]
async fn test_api_file_image_remove() {
    use catsquad_db::DbFileImageGetByHashErr;
    use catsquad_log::init_log;
    use catsquad_shared::SessionTokenKind;
    use catsquad_shared::UUID_ZERO;

    init_log();

    let server = crate::TestServer::new(0, "test_api_file_image_remove").await;

    let (_user1, session_key1) = server
        .user_add_full("prime", "prime@heyadora.com", "1234567890111GGd11$")
        .await;

    let input1_img = server.create_img_input(0).await;

    server
        .user_update_pfp(&[input1_img.saved_path.to_str().unwrap()], session_key1)
        .await
        .unwrap();

    // assert errors
    {
        let result = server
            .file_image_remove(input1_img.hash, session_key1)
            .await;
        assert!(matches!(result, Err(FileImageRemoveErr::Unauthorized(_))));

        let result = server.file_image_remove(input1_img.hash, UUID_ZERO).await;
        assert!(matches!(result, Err(FileImageRemoveErr::Unauthorized(_))));

        server.admin("prime").await;

        let result = server.file_image_remove(0, session_key1).await;
        assert!(matches!(result, Err(FileImageRemoveErr::FileNotFound)));
    }

    // assert success
    {
        let file_before = server
            .state
            .db
            .file_image_get_by_hash(SessionTokenKind::User(session_key1), input1_img.hash)
            .await;
        let remove_result = server
            .file_image_remove(input1_img.hash, session_key1)
            .await;
        let file_after = server
            .state
            .db
            .file_image_get_by_hash(SessionTokenKind::User(session_key1), input1_img.hash)
            .await;

        assert!(matches!(file_before, Ok(_)));
        assert!(matches!(remove_result, Ok(_)));
        assert!(matches!(file_after, Err(DbFileImageGetByHashErr::NotFound)));
    }
}
