use crate::{
    api::file_image_bytes_get_by_hash::read_direct_file_image, auth::SessionTokenV2,
    state::AppState,
};
use axum::{
    extract::{Path, State},
    response::IntoResponse,
};
use catsquad_shared::FileThumbnailBytesGetByHashParams;

pub async fn file_thumbnail_bytes_get_by_hash(
    auth_session_token: SessionTokenV2,
    State(app): State<AppState>,
    Path(params): Path<FileThumbnailBytesGetByHashParams>,
) -> impl IntoResponse {
    let file_hash = params.file_hash;

    read_direct_file_image(app, auth_session_token, file_hash, true).await
}

#[cfg(any(test, feature = "test_server"))]
mod test_utils {
    use crate::{TestServer, auth::create_auth_cookie_str};
    use axum::http::header;
    use catsquad_shared::{self as cs, Uuid, uuid_to_str};

    impl TestServer {
        pub async fn file_thumbnail_bytes_get_by_hash(
            &self,
            file_hash: i64,
            session_token: Uuid,
        ) -> Result<Vec<u8>, cs::FileImageBytesGetByHashErr> {
            self.client
                .file_thumbnail_bytes_get_by_hash(file_hash)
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
async fn test_api_file_thumbnail_bytes_by_hash() {
    use crate::api::file_image_bytes_get_by_hash::file_image_test_setup;
    use catsquad_log::init_log;

    init_log();
    let server = crate::TestServer::new(0, "test_api_file_thumbnail_bytes_by_hash").await;

    let (_user1, session_key1) = server
        .user_add_full("prime", "prime@heyadora.com", "1234567890111GGd11$")
        .await;

    file_image_test_setup(&server, session_key1, async |hash, token| {
        server.file_thumbnail_bytes_get_by_hash(hash, token).await
    })
    .await;
}
