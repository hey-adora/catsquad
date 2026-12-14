use anyhow::anyhow;
use axum::{
    Json,
    extract::{Query, State},
    http::StatusCode,
    response::IntoResponse,
};
use catsquad_db::{DbFileImageSearch, DbFileImageSearchBuilderErr};
use catsquad_shared::{
    FileImageSearchErr, FileImageSearchParams, FileImageSearchRes, FileImageState,
};

use crate::{auth::SessionTokenV2, state::AppState};

fn from_file_image_search(value: DbFileImageSearch) -> FileImageSearchRes {
    FileImageSearchRes {
        ips: value.ips,
        usernames: value.usernames,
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

pub fn from_param_image_state(param: Option<String>) -> Result<Option<FileImageState>, String> {
    let param = param.unwrap_or_default();
    if param.is_empty() {
        return Ok(None);
    }

    match FileImageState::try_from(param) {
        Ok(state) => Ok(Some(state)),
        Err(err) => Err(err),
    }
}

fn status_code(result: &Result<Vec<FileImageSearchRes>, FileImageSearchErr>) -> StatusCode {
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
    Query(params): Query<FileImageSearchParams>,
) -> impl IntoResponse {
    let state = params.state;
    let offset = params.offset.unwrap_or_default();
    let limit = params.limit.unwrap_or_default();
    let order = params.order.unwrap_or_default();
    let search = params.search_query.unwrap_or_default();

    let inner = async || -> Result<Vec<FileImageSearchRes>, FileImageSearchErr> {
        let state =
            from_param_image_state(state).map_err(|err| FileImageSearchErr::BadRequest(err))?;

        let images = app
            .db
            .image_search_images(
                auth_session_token.into(),
                offset,
                limit,
                state,
                order,
                search,
            )
            .await
            .map_err(from_file_image_search_err)?
            .into_iter()
            .map(from_file_image_search)
            .collect::<Vec<FileImageSearchRes>>();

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
    use catsquad_shared::{self as cs, FileImageState, Order, Uuid, uuid_to_str};

    impl TestServer {
        pub async fn file_image_search(
            &self,
            search: impl Into<String>,
            state: Option<FileImageState>,
            offset: usize,
            limit: usize,
            order: Order,
            session_token: Uuid,
        ) -> Result<Vec<cs::FileImageSearchRes>, cs::FileImageSearchErr> {
            self.client
                .file_image_search(search, state, offset, limit, order)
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
    use catsquad_shared::Order;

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

        let imgs = server
            .file_image_search("", None, 0, 0, Order::ThreeTwoOne, session_token1)
            .await
            .unwrap();
        assert_eq!(imgs.len(), 1);
        assert_eq!(imgs[0].hash, image.hash);
    }

    // assert success - state
    {
        let imgs = server
            .file_image_search(
                "",
                Some(FileImageState::Process),
                0,
                0,
                Order::ThreeTwoOne,
                session_token1,
            )
            .await
            .unwrap();
        assert_eq!(imgs.len(), 1);
        assert_eq!(imgs[0].hash, image.hash);

        let imgs = server
            .file_image_search(
                "",
                Some(FileImageState::Active),
                0,
                0,
                Order::ThreeTwoOne,
                session_token1,
            )
            .await
            .unwrap();
        assert_eq!(imgs.len(), 0);
    }
}
