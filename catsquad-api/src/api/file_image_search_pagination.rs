use crate::{
    api::file_image_search_images::from_param_image_state, auth::SessionTokenV2, state::AppState,
};
use axum::{
    Json,
    extract::{Query, State},
    http::StatusCode,
    response::IntoResponse,
};
use catsquad_db::DbFileImageSearchBuilderErr;
use catsquad_shared::{
    FileImageSearchPaginationErr, FileImageSearchPaginationParams, FileImageSearchPaginationRes,
};

fn from_file_image_search_err(value: DbFileImageSearchBuilderErr) -> FileImageSearchPaginationErr {
    match value {
        DbFileImageSearchBuilderErr::Db(_) => FileImageSearchPaginationErr::InternalServerErr,
        DbFileImageSearchBuilderErr::InternalError => {
            FileImageSearchPaginationErr::InternalServerErr
        }
        DbFileImageSearchBuilderErr::Unauthorized(err) => {
            FileImageSearchPaginationErr::Unauthorized(err)
        }
    }
}

fn status_code(
    result: &Result<FileImageSearchPaginationRes, FileImageSearchPaginationErr>,
) -> StatusCode {
    match result {
        Ok(_) => StatusCode::OK,
        Err(FileImageSearchPaginationErr::Unauthorized(_)) => StatusCode::UNAUTHORIZED,
        Err(FileImageSearchPaginationErr::BadRequest(_)) => StatusCode::BAD_REQUEST,
        Err(FileImageSearchPaginationErr::InternalServerErr) => StatusCode::INTERNAL_SERVER_ERROR,
    }
}

pub async fn file_image_search_pagination(
    auth_session_token: SessionTokenV2,
    State(app): State<AppState>,
    Query(params): Query<FileImageSearchPaginationParams>,
) -> impl IntoResponse {
    let state = params.state;
    let search = params.search_query.unwrap_or_default();

    let inner = async || -> Result<FileImageSearchPaginationRes, FileImageSearchPaginationErr> {
        let state = from_param_image_state(state)
            .map_err(|err| FileImageSearchPaginationErr::BadRequest(err))?;

        let total_count = app
            .db
            .image_search_pagination(auth_session_token.into(), state, search)
            .await
            .map_err(from_file_image_search_err)?;

        Ok(FileImageSearchPaginationRes {
            total_count: total_count as usize,
        })
    };

    let result = inner().await;
    let status_code = status_code(&result);

    (status_code, Json(result))
}

#[cfg(any(test, feature = "test_server"))]
mod test_utils {
    use crate::{TestServer, auth::create_auth_cookie_str};
    use axum::http::header;
    use catsquad_shared::{self as cs, FileImageState, Uuid, uuid_to_str};

    impl TestServer {
        pub async fn file_image_search_pagination(
            &self,
            search: impl Into<String>,
            state: Option<FileImageState>,
            session_token: Uuid,
        ) -> Result<cs::FileImageSearchPaginationRes, cs::FileImageSearchPaginationErr> {
            self.client
                .file_image_search_pagination(search, state)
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
async fn test_api_file_image_search_pagination() {
    use catsquad_log::init_log;

    init_log();

    let server = crate::TestServer::new(0, "test_api_file_image_search_pagination").await;

    let (_user1, session_token1) = server
        .user_add_full("prime", "prime@heyadora.com", "1234567890111GGd11$")
        .await;

    let post1 = server
        .post_add("title", "description1", "tags1", session_token1)
        .await
        .unwrap();

    let _image = server
        .post_update_image_add(post1.id, &["../assets/favicon.ico"], session_token1)
        .await
        .unwrap();

    // assert success
    {
        server.admin("prime").await;

        let pagination = server
            .file_image_search_pagination("", None, session_token1)
            .await
            .unwrap();
        assert_eq!(pagination.total_count, 1);
    }
}
