use crate::{auth::SessionTokenV2, state::AppState};
use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
    response::IntoResponse,
};
use catsquad_db::DbFileImageUpdateStateErr;
use catsquad_shared::{FileImageState, FileImageUpdateStateErr, FileImageUpdateStateParams};

fn from_file_image_update_state_err(value: DbFileImageUpdateStateErr) -> FileImageUpdateStateErr {
    match value {
        DbFileImageUpdateStateErr::NotFound => FileImageUpdateStateErr::FileNotFound,
        DbFileImageUpdateStateErr::Unauthorized(err) => FileImageUpdateStateErr::Unauthorized(err),
        DbFileImageUpdateStateErr::Db(_) => FileImageUpdateStateErr::InternalServerErr,
        DbFileImageUpdateStateErr::InternalError(_) => FileImageUpdateStateErr::InternalServerErr,
    }
}

fn status_code(result: &Result<(), FileImageUpdateStateErr>) -> StatusCode {
    match result {
        Ok(_) => StatusCode::OK,
        Err(FileImageUpdateStateErr::Unauthorized(_)) => StatusCode::UNAUTHORIZED,
        Err(FileImageUpdateStateErr::FileNotFound) => StatusCode::NOT_FOUND,
        Err(FileImageUpdateStateErr::BadRequest(_)) => StatusCode::BAD_REQUEST,
        Err(FileImageUpdateStateErr::InternalServerErr) => StatusCode::INTERNAL_SERVER_ERROR,
    }
}

pub async fn file_image_update_state(
    auth_session_token: SessionTokenV2,
    State(app): State<AppState>,
    Path(params): Path<FileImageUpdateStateParams>,
) -> impl IntoResponse {
    let file_hash = params.file_hash;
    let file_state = params.file_state;
    let time = app.get_time_micro();

    let inner = async || -> Result<(), FileImageUpdateStateErr> {
        let file_state = FileImageState::try_from(file_state.as_str())
            .map_err(FileImageUpdateStateErr::BadRequest)?;

        app.db
            .file_image_update_state(auth_session_token.into(), time, file_hash, file_state)
            .await
            .map_err(from_file_image_update_state_err)?;

        Ok(())
    };

    let result = inner().await;
    let status_code = status_code(&result);

    (status_code, Json(result))
}

#[cfg(test)]
mod test_utils {
    use crate::{TestServer, auth::create_auth_cookie_str};
    use axum::http::header;
    use catsquad_shared::{self as cs, FileImageState, Uuid, uuid_to_str};

    impl TestServer {
        pub async fn file_image_update_state(
            &self,
            file_hash: i64,
            state: FileImageState,
            session_token: Uuid,
        ) -> Result<(), cs::FileImageUpdateStateErr> {
            self.client
                .file_image_update_state(file_hash, state)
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
async fn test_api_file_image_update_state() {
    use catsquad_log::init_log;
    use catsquad_shared::FileImageState;
    use catsquad_shared::UUID_ZERO;

    init_log();

    let server = crate::TestServer::new(0, "test_api_file_image_update_state").await;

    let (_user1, session_token1) = server
        .user_add_full("prime", "prime@heyadora.com", "1234567890111GGd11$")
        .await;

    let input_img1 = server.create_img_input(0).await;

    server
        .user_update_pfp(&[input_img1.saved_path.to_str().unwrap()], session_token1)
        .await
        .unwrap();

    // assert error
    {
        let result = server
            .file_image_update_state(input_img1.hash, FileImageState::Active, session_token1)
            .await;

        assert!(matches!(
            result,
            Err(FileImageUpdateStateErr::Unauthorized(_))
        ));

        let result = server
            .file_image_update_state(input_img1.hash, FileImageState::Active, UUID_ZERO)
            .await;

        assert!(matches!(
            result,
            Err(FileImageUpdateStateErr::Unauthorized(_))
        ));

        // TODO maybe create role with only the needed roles
        // which would assert if the correct role is required
        server.admin("prime").await;

        let result = server
            .file_image_update_state(0, FileImageState::Active, session_token1)
            .await;

        assert!(matches!(result, Err(FileImageUpdateStateErr::FileNotFound)));
    }

    // assert success
    {
        let result = server
            .file_image_update_state(input_img1.hash, FileImageState::Active, session_token1)
            .await;
        assert!(matches!(result, Ok(_)));

        let state = server
            .file_image_state_get_by_hash(input_img1.hash)
            .await
            .unwrap();
        assert_eq!(state.state, FileImageState::Active);
    }
}
