use crate::{auth::SessionTokenV2, state::AppState};
use axum::{
    Form, Json,
    extract::{Path, State},
    http::StatusCode,
    response::IntoResponse,
};
use catsquad_db::DbUserUpdateRolesByIdsErr;
use catsquad_shared::{
    UserUpdateRolesByIdsErr, UserUpdateRolesByIdsParams, UserUpdateRolesByIdsReq,
};

fn from_db_user_update_state_err(value: DbUserUpdateRolesByIdsErr) -> UserUpdateRolesByIdsErr {
    match value {
        DbUserUpdateRolesByIdsErr::DuplicateIds { roles_ids } => {
            UserUpdateRolesByIdsErr::DuplicateIds { roles_ids }
        }
        DbUserUpdateRolesByIdsErr::UserNotFound { username } => {
            UserUpdateRolesByIdsErr::UserNotFound { username }
        }
        DbUserUpdateRolesByIdsErr::RoleNotFound { roles_ids } => {
            UserUpdateRolesByIdsErr::RoleNotFound { roles_ids }
        }
        DbUserUpdateRolesByIdsErr::Unauthorized(err) => UserUpdateRolesByIdsErr::Unauthorized(err),
        DbUserUpdateRolesByIdsErr::Db(_) => UserUpdateRolesByIdsErr::InternalServer,
    }
}

fn status_code(result: &Result<(), UserUpdateRolesByIdsErr>) -> StatusCode {
    match result {
        Ok(_) => StatusCode::OK,
        Err(UserUpdateRolesByIdsErr::RoleNotFound { .. }) => StatusCode::NOT_FOUND,
        Err(UserUpdateRolesByIdsErr::UserNotFound { .. }) => StatusCode::NOT_FOUND,
        Err(UserUpdateRolesByIdsErr::Unauthorized(_)) => StatusCode::UNAUTHORIZED,
        Err(UserUpdateRolesByIdsErr::DuplicateIds { .. }) => StatusCode::BAD_REQUEST,
        Err(UserUpdateRolesByIdsErr::BadRequest(_)) => StatusCode::BAD_REQUEST,
        Err(UserUpdateRolesByIdsErr::InternalServer) => StatusCode::INTERNAL_SERVER_ERROR,
    }
}

pub async fn user_update_roles_by_ids(
    auth_session_token: SessionTokenV2,
    State(app): State<AppState>,
    Path(params): Path<UserUpdateRolesByIdsParams>,
    Form(req): Form<UserUpdateRolesByIdsReq>,
) -> impl IntoResponse {
    let time = app.get_time_micro();
    let username = params.username;
    let roles_ids = req.roles_ids;

    let inner = async || -> Result<(), UserUpdateRolesByIdsErr> {
        app.db
            .user_update_roles_by_ids(auth_session_token.into(), time, username, roles_ids)
            .await
            .map_err(from_db_user_update_state_err)?;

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
    use std::fmt::Display;

    impl TestServer {
        pub async fn user_update_roles_by_ids(
            &self,
            username: impl Display,
            roles_ids: Vec<i64>,
            session_token: Uuid,
        ) -> Result<(), cs::UserUpdateRolesByIdsErr> {
            self.client
                .user_update_roles_by_ids(username, roles_ids)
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
async fn test_api_user_update_roles_by_ids() {
    use catsquad_log::init_log;
    use catsquad_shared::UUID_ZERO;

    init_log();
    let server = crate::TestServer::new(0, "test_api_user_update_roles_by_ids").await;

    let pss = "a1234567890111GG11$";
    let (_user1, token1) = server.user_add_full("hey", "hey@heyadora.com", pss).await;
    let (_user2, token2) = server.user_add_full("hey2", "hey2@heyadora.com", pss).await;

    // assert errors
    {
        let result = server
            .user_update_roles_by_ids("hey", vec![], UUID_ZERO)
            .await;
        assert!(matches!(
            result,
            Err(UserUpdateRolesByIdsErr::Unauthorized(_))
        ));

        let result = server.user_update_roles_by_ids("hey", vec![], token1).await;
        assert!(matches!(
            result,
            Err(UserUpdateRolesByIdsErr::Unauthorized(_))
        ));

        server.admin("hey2").await;

        let result = server
            .user_update_roles_by_ids("hey", vec![1, 1], token2)
            .await;
        assert!(matches!(
            result,
            Err(UserUpdateRolesByIdsErr::DuplicateIds { .. })
        ));

        let result = server
            .user_update_roles_by_ids("hey", vec![0], token2)
            .await;
        assert!(matches!(
            result,
            Err(UserUpdateRolesByIdsErr::RoleNotFound { .. })
        ));

        let result = server
            .user_update_roles_by_ids("hey99", vec![], token2)
            .await;
        assert!(matches!(
            result,
            Err(UserUpdateRolesByIdsErr::UserNotFound { .. })
        ));
    }

    // assert success
    {
        let user = server.user_get_by_username("hey", UUID_ZERO).await.unwrap();
        assert_eq!(user.roles_ids, vec![] as Vec<i64>);

        let role_mod = server.role_add("mod", vec![], token2).await.unwrap();
        let role_regular = server.role_add("regular", vec![], token2).await.unwrap();
        let role_foo = server.role_add("foo", vec![], token2).await.unwrap();

        let result = server
            .user_update_roles_by_ids("hey", vec![role_mod.id], token2)
            .await;
        assert!(matches!(result, Ok(_)));

        let user = server.user_get_by_username("hey", UUID_ZERO).await.unwrap();
        assert_eq!(user.roles_ids, vec![role_mod.id] as Vec<i64>);

        let result = server
            .user_update_roles_by_ids("hey", vec![role_foo.id, role_regular.id], token2)
            .await;
        assert!(matches!(result, Ok(_)));

        // assert that it maintains order
        let user = server.user_get_by_username("hey", UUID_ZERO).await.unwrap();
        assert_eq!(
            user.roles_ids,
            vec![role_foo.id, role_regular.id] as Vec<i64>
        );
    }
}
