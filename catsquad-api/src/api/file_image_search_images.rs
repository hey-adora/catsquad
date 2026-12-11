use axum::{
    Json,
    extract::{Query, State},
    http::StatusCode,
    response::IntoResponse,
};
use catsquad_db::{DbFileImageSearch, DbFileImageSearchBuilderErr};
use catsquad_shared::{FileImageSearch, FileImageSearchErr, FileImageState, ImageSearchParams};

use crate::{auth::SessionTokenV2, state::AppState};

fn from_file_image_search(value: DbFileImageSearch) -> FileImageSearch {
    FileImageSearch {
        hash: value.hash,
        state: value.state,
    }
}

fn from_file_image_search_err(value: DbFileImageSearchBuilderErr) -> FileImageSearchErr {
    match value {
        DbFileImageSearchBuilderErr::Db(_) => FileImageSearchErr::InternalServerErr,
        DbFileImageSearchBuilderErr::InternalError => FileImageSearchErr::InternalServerErr,
        DbFileImageSearchBuilderErr::Unauthorized(err) => FileImageSearchErr::Unauthorized(err),
    }
}

fn from_param_state(param: Option<String>) -> Result<Option<FileImageState>, FileImageSearchErr> {
    let param = param.unwrap_or_default();
    if param.is_empty() {
        return Ok(None);
    }

    match FileImageState::try_from(param) {
        Ok(state) => Ok(Some(state)),
        Err(err) => Err(FileImageSearchErr::BadRequest(err)),
    }
}

fn status_code(result: &Result<Vec<FileImageSearch>, FileImageSearchErr>) -> StatusCode {
    match result {
        Ok(_) => StatusCode::OK,
        Err(FileImageSearchErr::Unauthorized(_)) => StatusCode::UNAUTHORIZED,
        Err(FileImageSearchErr::BadRequest(_)) => StatusCode::BAD_REQUEST,
        Err(FileImageSearchErr::InternalServerErr) => StatusCode::INTERNAL_SERVER_ERROR,
    }
}

pub async fn file_image_search(
    auth_session_token: SessionTokenV2,
    State(app): State<AppState>,
    Query(params): Query<ImageSearchParams>,
) -> impl IntoResponse {
    let state = params.state;

    let inner = async || -> Result<Vec<FileImageSearch>, FileImageSearchErr> {
        let state = from_param_state(state)?;

        let images = app
            .db
            .image_search_images(auth_session_token.into(), 0, 0, state)
            .await
            .map_err(from_file_image_search_err)?
            .into_iter()
            .map(from_file_image_search)
            .collect::<Vec<FileImageSearch>>();

        Ok(images)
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
        pub async fn file_image_search(
            &self,
            session_token: Uuid,
        ) -> Result<Vec<cs::FileImageSearch>, cs::FileImageSearchErr> {
            self.client
                .file_image_search()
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

// TODO check auth in this test too
#[cfg(test)]
#[tokio::test]
async fn test_api_file_image_search() {
    use catsquad_log::init_log;

    init_log();

    let server = crate::TestServer::new(0, "test_api_file_image_search").await;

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

    // assert success
    {
        server.admin("prime").await;

        let imgs = server.file_image_search(session_token1).await.unwrap();
        assert_eq!(imgs.len(), 1);
        assert_eq!(imgs[0].hash, image.hash);
    }
}
