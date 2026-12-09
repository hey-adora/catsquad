use axum::{Json, extract::State, http::StatusCode, response::IntoResponse};
use catsquad_db::{DbFileImageSearch, DbFileImageSearchErr};
use catsquad_shared::{FileImageSearch, FileImageSearchErr};

use crate::{auth::SessionTokenV2, state::AppState};

fn from_file_image_search(value: DbFileImageSearch) -> FileImageSearch {
    FileImageSearch {
        hash: value.hash,
        state: value.state,
    }
}

fn from_file_image_search_err(value: DbFileImageSearchErr) -> FileImageSearchErr {
    match value {
        DbFileImageSearchErr::Db(_) => FileImageSearchErr::InternalServerErr,
        DbFileImageSearchErr::Unauthorized(err) => FileImageSearchErr::Unauthorized(err),
    }
}

fn status_code(result: &Result<Vec<FileImageSearch>, FileImageSearchErr>) -> StatusCode {
    match result {
        Ok(_) => StatusCode::OK,
        Err(FileImageSearchErr::Unauthorized(_)) => StatusCode::UNAUTHORIZED,
        Err(FileImageSearchErr::InternalServerErr) => StatusCode::INTERNAL_SERVER_ERROR,
    }
}

pub async fn file_image_search(
    auth_session_token: SessionTokenV2,
    State(app): State<AppState>,
) -> impl IntoResponse {
    let inner = async || -> Result<Vec<FileImageSearch>, FileImageSearchErr> {
        let images = app
            .db
            .file_image_search(auth_session_token.into())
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
    use crate::TestServer;
    use catsquad_shared::{self as cs};

    impl TestServer {
        pub async fn file_image_search(
            &self,
        ) -> Result<Vec<cs::FileImageSearch>, cs::FileImageSearchErr> {
            self.client
                .file_image_search()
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

    let imgs = server.file_image_search().await.unwrap();
    assert_eq!(imgs.len(), 1);
    assert_eq!(imgs[0].hash, image.hash);
}
