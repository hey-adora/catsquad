use crate::{auth::SessionTokenV2, state::AppState};
use axum::{Json, extract::State, http::StatusCode, response::IntoResponse};
use catsquad_db::{DbUserGetBySessionAndRolesErr, DbUserGetBySessionAndRolesSimpleErr};
use catsquad_shared::{NsfwDetectorGetThresholdsErr, NsfwDetectorGetThresholdsRes, RoleValue};

fn from_user_get_by_session_and_roles_err(
    value: DbUserGetBySessionAndRolesErr,
) -> NsfwDetectorGetThresholdsErr {
    match DbUserGetBySessionAndRolesSimpleErr::from(value) {
        DbUserGetBySessionAndRolesSimpleErr::Unauthorized(err) => {
            NsfwDetectorGetThresholdsErr::Unauthorized(err)
        }
        DbUserGetBySessionAndRolesSimpleErr::Db(_err) => {
            NsfwDetectorGetThresholdsErr::InternalServerErr
        }
    }
}

pub fn status_code(
    result: &Result<NsfwDetectorGetThresholdsRes, NsfwDetectorGetThresholdsErr>,
) -> StatusCode {
    match result {
        Ok(_) => StatusCode::OK,
        Err(NsfwDetectorGetThresholdsErr::Unauthorized(_)) => StatusCode::UNAUTHORIZED,
        Err(NsfwDetectorGetThresholdsErr::BadRequest(_)) => StatusCode::BAD_REQUEST,
        Err(NsfwDetectorGetThresholdsErr::InternalServerErr) => StatusCode::INTERNAL_SERVER_ERROR,
    }
}

pub async fn nsfw_detector_get_thresholds(
    State(app): State<AppState>,
    auth_session_token: SessionTokenV2,
) -> impl IntoResponse {
    let inner = async || -> Result<NsfwDetectorGetThresholdsRes, NsfwDetectorGetThresholdsErr> {
        // check auth
        let _user = app
            .db
            .auth_required(
                auth_session_token.into(),
                &[RoleValue::PermissionNsfwDetectorGetThresholds],
            )
            .await
            .map_err(from_user_get_by_session_and_roles_err)?;

        let (nsfw_score, sfw_score) = app.get_nsfw_detector_threshold().await;

        Ok(NsfwDetectorGetThresholdsRes {
            nsfw_score,
            sfw_score,
        })
    };

    let result = inner().await;
    let status_code = status_code(&result);

    (status_code, Json(result))
}

#[cfg(test)]
mod test_utils {
    use axum::http::header;
    use catsquad_shared::{self as cs, Uuid, uuid_to_str};

    use crate::{TestServer, auth::create_auth_cookie_str};

    impl TestServer {
        pub async fn nsfw_detector_get_thresholds(
            &self,
            session_token: Uuid,
        ) -> Result<cs::NsfwDetectorGetThresholdsRes, cs::NsfwDetectorGetThresholdsErr> {
            self.client
                .nsfw_detector_get_thresholds()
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
async fn test_api_nsfw_detector_get_thresholds() {
    use catsquad_log::prelude::*;
    use catsquad_shared::NsfwDetectorGetThresholdsErr;
    use catsquad_shared::UUID_ZERO;

    init_log();

    let server = crate::TestServer::new(0, "test_api_nsfw_detector_get_thresholds").await;

    let (_user1, token1) = server
        .user_add_full("prime", "prime@heyadora.com", "drjig)E$JT09jt)J$t0gdfg")
        .await;

    // assert error get
    {
        let result = server.nsfw_detector_get_thresholds(token1).await;
        assert!(matches!(
            result,
            Err(NsfwDetectorGetThresholdsErr::Unauthorized(_))
        ));

        let result = server.nsfw_detector_get_thresholds(UUID_ZERO).await;
        assert!(matches!(
            result,
            Err(NsfwDetectorGetThresholdsErr::Unauthorized(_))
        ));
    }

    // assert success
    {
        server.admin("prime").await;

        let result = server.nsfw_detector_get_thresholds(token1).await.unwrap();

        assert_eq!((result.nsfw_score, result.sfw_score), (1.0, 1.0));
    }
}
