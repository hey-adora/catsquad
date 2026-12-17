use crate::{auth::SessionTokenV2, state::AppState};
use axum::{Form, Json, extract::State, http::StatusCode, response::IntoResponse};
use catsquad_db::{DbUserGetBySessionAndRolesErr, DbUserGetBySessionAndRolesSimpleErr};
use catsquad_shared::{
    NsfwDetectorUpdateThresholdsErr, NsfwDetectorUpdateThresholdsReq, RoleValue,
};

fn from_user_get_by_session_and_roles_err(
    value: DbUserGetBySessionAndRolesErr,
) -> NsfwDetectorUpdateThresholdsErr {
    match DbUserGetBySessionAndRolesSimpleErr::from(value) {
        DbUserGetBySessionAndRolesSimpleErr::Unauthorized(err) => {
            NsfwDetectorUpdateThresholdsErr::Unauthorized(err)
        }
        DbUserGetBySessionAndRolesSimpleErr::Db(_err) => {
            NsfwDetectorUpdateThresholdsErr::InternalServerErr
        }
    }
}

pub fn status_code(result: &Result<(), NsfwDetectorUpdateThresholdsErr>) -> StatusCode {
    match result {
        Ok(_) => StatusCode::OK,
        Err(NsfwDetectorUpdateThresholdsErr::Unauthorized(_)) => StatusCode::UNAUTHORIZED,
        Err(NsfwDetectorUpdateThresholdsErr::BadRequest(_)) => StatusCode::BAD_REQUEST,
        Err(NsfwDetectorUpdateThresholdsErr::InternalServerErr) => {
            StatusCode::INTERNAL_SERVER_ERROR
        }
    }
}

pub async fn nsfw_detector_update_thresholds(
    State(app): State<AppState>,
    auth_session_token: SessionTokenV2,
    Form(req): Form<NsfwDetectorUpdateThresholdsReq>,
) -> impl IntoResponse {
    let (nsfw_score, sfw_score) = (req.nsfw_score, req.sfw_score);

    let inner = async || -> Result<(), NsfwDetectorUpdateThresholdsErr> {
        app.set_nsfw_detector_threshold(nsfw_score, sfw_score).await;
        app.save_config().await;

        // check auth
        let _user = app
            .db
            .auth_required(
                auth_session_token.into(),
                &[RoleValue::PermissionNsfwDetectorUpdateThresholds],
            )
            .await
            .map_err(from_user_get_by_session_and_roles_err)?;

        Ok(())
    };

    let result = inner().await;
    let status_code = status_code(&result);

    (status_code, Json(result))
}

#[cfg(any(test, feature = "test_server"))]
mod test_utils {
    use axum::http::header;
    use catsquad_shared::{self as cs, Uuid, uuid_to_str};

    use crate::{TestServer, auth::create_auth_cookie_str};

    impl TestServer {
        pub async fn nsfw_detector_update_thresholds(
            &self,
            nsfw_score: f32,
            sfw_score: f32,
            session_token: Uuid,
        ) -> Result<(), cs::NsfwDetectorUpdateThresholdsErr> {
            self.client
                .nsfw_detector_update_thresholds(nsfw_score, sfw_score)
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
async fn test_api_nsfw_detector_update_thresholds() {
    use catsquad_log::prelude::*;
    use catsquad_shared::UUID_ZERO;

    init_log();

    let server = crate::TestServer::new(0, "test_api_nsfw_detector_update_thresholds").await;

    let (_user1, token1) = server
        .user_add_full("prime", "prime@heyadora.com", "drjig)E$JT09jt)J$t0gdfg")
        .await;

    // assert error set
    {
        let result = server
            .nsfw_detector_update_thresholds(0.6, 0.2, token1)
            .await;

        assert!(matches!(
            result,
            Err(NsfwDetectorUpdateThresholdsErr::Unauthorized(_))
        ));

        let result = server
            .nsfw_detector_update_thresholds(0.6, 0.2, UUID_ZERO)
            .await;

        assert!(matches!(
            result,
            Err(NsfwDetectorUpdateThresholdsErr::Unauthorized(_))
        ));
    }

    // assert success
    {
        server.admin("prime").await;

        let update_result = server
            .nsfw_detector_update_thresholds(0.6, 0.2, token1)
            .await;

        let get_result = server.nsfw_detector_get_thresholds(token1).await.unwrap();

        assert!(matches!(update_result, Ok(_)));
        assert_eq!((get_result.nsfw_score, get_result.sfw_score), (0.6, 0.2));
    }
}
