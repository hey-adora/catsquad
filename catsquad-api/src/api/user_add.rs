use crate::{
    UserAgent,
    auth::{create_auth_cookie, hash_password},
    server::promote_admin::promote_admin,
    state::AppState,
};
use axum::{
    Form, Json,
    extract::{ConnectInfo, State},
    http::{HeaderMap, StatusCode},
    response::IntoResponse,
};
use axum_client_ip::XRealIp as ClientIp;
use catsquad_db::{DbSessionAddErr, DbUser, DbUserAddErr, DbUserGet};
use catsquad_log::prelude::*;
use catsquad_shared::{
    MAX_STORAGE, MAX_STORAGE_PER_FILE, SensitiveUserRes, UserAddErr, UserAddReq, validate_password,
    validate_username,
};
use std::net::{IpAddr, Ipv4Addr, SocketAddr};

// pub fn from_db_user_redacted(value: DbUser) -> RedactedUserRes {
//     RedactedUserRes {
//         // key: value.id,
//         username: value.username,
//         pfp_hash: value.pfp_image_hash,
//         pfp_proccesed: value.pfp_image_proccesed,
//         support: value.support,
//         aboutme: value.aboutme,
//         created_at: value.created_at,
//     }
// }

pub fn from_db_user_sensitive(value: DbUser) -> SensitiveUserRes {
    SensitiveUserRes {
        // key: id_to_string(value.id),
        roles_ids: value.roles,
        username: value.username,
        pfp_hash: value.pfp_image_hash,
        roles_values: Vec::new(),
        pfp_proccesed: value.pfp_image_proccesed,
        max_storage_bytes: value.max_storage_bytes,
        email: value.email,
        created_at: value.created_at,
    }
}

pub fn from_db_user_get_sensitive(value: DbUserGet) -> SensitiveUserRes {
    SensitiveUserRes {
        // key: id_to_string(value.id),
        roles_ids: value.roles,
        username: value.username,
        pfp_hash: value.pfp_image_hash,
        pfp_proccesed: value.pfp_image_proccesed,
        roles_values: value.roles_values,
        max_storage_bytes: value.max_storage_bytes,
        email: value.email,
        created_at: value.created_at,
    }
}

fn from_db_user_add_err(value: DbUserAddErr) -> UserAddErr {
    match value {
        DbUserAddErr::EmailIsTaken => UserAddErr::EmailIsTaken,
        DbUserAddErr::UsernameIsTaken => UserAddErr::UsernameIsTaken,
        DbUserAddErr::InviteNotFound => UserAddErr::InviteNotFound,
        DbUserAddErr::InviteAlreadyUsed => UserAddErr::InviteAlreadyUsed,
        DbUserAddErr::InviteExpired => UserAddErr::InviteExpired,
        DbUserAddErr::Db(_) => UserAddErr::InternalServer,
    }
}

fn from_db_session_add_err(value: DbSessionAddErr) -> UserAddErr {
    match value {
        _ => UserAddErr::InternalServer,
    }
}

fn from_argon_err(value: argon2::password_hash::Error) -> UserAddErr {
    match value {
        _ => UserAddErr::InternalServer,
    }
}

fn status_code(result: &Result<SensitiveUserRes, UserAddErr>) -> StatusCode {
    match result {
        Ok(_) => StatusCode::OK,
        Err(UserAddErr::InvalidInput { .. }) => StatusCode::BAD_REQUEST,
        Err(UserAddErr::EmailIsTaken) => StatusCode::BAD_REQUEST,
        Err(UserAddErr::UsernameIsTaken) => StatusCode::BAD_REQUEST,
        Err(UserAddErr::InviteNotFound) => StatusCode::BAD_REQUEST,
        Err(UserAddErr::InviteAlreadyUsed) => StatusCode::BAD_REQUEST,
        Err(UserAddErr::InviteExpired) => StatusCode::BAD_REQUEST,
        Err(UserAddErr::BadRequest(_)) => StatusCode::BAD_REQUEST,
        Err(UserAddErr::InternalServer) => StatusCode::INTERNAL_SERVER_ERROR,
    }
}

/// username cant contain ',' because its used as last_char marker in api_user_remove_by_usernames
/// check in catsquad_shared/api/user_remove_by_username
pub async fn user_add(
    ConnectInfo(connect_info): ConnectInfo<SocketAddr>, // TODO when using reverse proxy, get the real IP instead
    UserAgent(user_agent): UserAgent,
    // ClientIp(ip): ClientIp,
    State(app): State<AppState>,
    Form(req): Form<UserAddReq>,
) -> impl IntoResponse {
    let time = app.get_time_micro();
    let inner = async || -> Result<SensitiveUserRes, UserAddErr> {
        let username = req.username.trim().to_lowercase();
        let password = req.password;
        let invite_token = req.invite_token;
        let username_err = validate_username(&username);
        let password_err = validate_password(&password);

        if username_err.is_err() || password_err.is_err() {
            return Err(UserAddErr::InvalidInput {
                username: username_err.err(),
                password: password_err.err(),
            });
        }

        let password = hash_password(password)
            .inspect_err(|err| error!("{err}"))
            .map_err(from_argon_err)?;

        let mut user = app
            .db
            .user_add(
                time,
                username,
                password,
                invite_token,
                MAX_STORAGE,
                MAX_STORAGE_PER_FILE,
                connect_info.ip(),
                user_agent,
            )
            .await
            .map_err(from_db_user_add_err)?;

        // promote admin
        {
            if app.get_keep_checking_if_admin_promoted() {
                let admin_username = app.get_admin_username().await;
                if !admin_username.is_empty() && user.username == admin_username {
                    let Ok(admin_role_id) = promote_admin(app.clone()).await else {
                        return Err(UserAddErr::InternalServer);
                    };
                    user.roles.push(admin_role_id);
                }
            }
        }

        let user = from_db_user_sensitive(user);
        Ok(user)
    };
    let user_add_result = inner().await;
    match user_add_result {
        Ok(user) => {
            let session_add_result = app
                .db
                .session_add(time, &user.email)
                .await
                .map_err(from_db_session_add_err);

            let headers = match session_add_result {
                Ok(session) => create_auth_cookie(session.token),
                Err(_) => {
                    let headers = HeaderMap::new();
                    let status_code = StatusCode::INTERNAL_SERVER_ERROR;
                    let result = Err(UserAddErr::InternalServer);
                    return (status_code, headers, Json(result));
                }
            };

            let result = Ok(user);
            let status_code = status_code(&result);
            (status_code, headers, Json(result))
        }

        Err(err) => {
            let result = Err(err);
            let status_code = status_code(&result);
            let headers = HeaderMap::new();
            (status_code, headers, Json(result))
        }
    }
}

#[cfg(any(test, feature = "test_server"))]
mod test_utils {
    use axum::http::{
        HeaderName,
        header::{self, SET_COOKIE},
    };
    use catsquad_db::{DbUser, DbUserGet};
    use catsquad_shared::{self as cs, SessionTokenKind, Uuid, str_to_uuid};

    use crate::{
        TestServer,
        api::user_add::{SensitiveUserRes, UserAddErr},
        auth::{auth_token_get, create_auth_cookie_str},
    };

    impl TestServer {
        pub async fn user_add(
            &self,
            username: impl Into<String>,
            invite_key: Uuid,
            password: impl Into<String>,
        ) -> Result<cs::SensitiveUserRes, cs::UserAddErr> {
            self.client
                .user_add(username, invite_key, password)
                .send()
                .await
                .into_json()
                .await
        }
        pub async fn user_add_with_session(
            &self,
            username: impl Into<String>,
            invite_key: Uuid,
            password: impl Into<String>,
        ) -> (cs::SensitiveUserRes, Uuid) {
            let res = self
                .client
                .user_add(username, invite_key, password)
                .send()
                .await;
            let headers = res.get_headers().unwrap();
            let session_key = auth_token_get(&headers, header::SET_COOKIE).unwrap();
            let session_key = str_to_uuid(session_key);
            let result = res.into_json().await.unwrap();
            (result, session_key)
        }
        pub async fn user_add_full(
            &self,
            username: impl Into<String>,
            email: impl Into<String>,
            password: impl Into<String>,
        ) -> (DbUserGet, Uuid) {
            let username = username.into();
            let email = email.into();
            let password = password.into();
            let _invite = self
                .client
                .invite_add(email.clone())
                .send()
                .await
                .into_json()
                .await
                .unwrap();
            // let invite = self.invite_add(email.clone()).await.unwrap();
            let invite = self
                .state
                .db
                .invite_get_all()
                .await
                .unwrap()
                .into_iter()
                .find(|v| !v.used && v.email == email)
                .unwrap()
                .token
                .clone();
            let res = self
                .client
                .user_add(username, invite, password)
                .send()
                .await;
            let headers = res.get_headers().unwrap();
            let session_token = auth_token_get(&headers, header::SET_COOKIE).unwrap();
            let session_token = str_to_uuid(session_token);
            let _res = res.into_json().await.unwrap();

            // let session_key = res.get_auth_token().unwrap();
            // let res = res.into_res().await;
            let user = self
                .state
                .db
                .user_get_by_email(SessionTokenKind::None, email)
                .await
                .unwrap();
            (user, session_token)
        }
    }
}

// #[cfg(test)]
// mod test_utils {
//     use crate::{TestServer, auth::create_auth_cookie_str};
//     use axum::http::header;
//     use catsquad_shared as cs;

//     impl TestServer {
//         pub async fn email_change_update_cancel(
//             &self,
//             email_change_key: impl Into<String>,
//             session_key: impl Into<String>,
//         ) -> Result<cs::EmailChangeRes, cs::EmailChangeUpdateCancelErr> {
//             self.client
//                 .email_change_update_cancel(email_change_key)
//                 .header_add(header::COOKIE, create_auth_cookie_str(session_key.into()))
//                 .send()
//                 .await
//                 .into_res()
//                 .await
//         }
//     }
// }

#[cfg(test)]
#[tokio::test]
async fn test_api_user_add() {
    init_log();
    let server = crate::TestServer::new(0, "test_api_user_add").await;

    // invalid input
    {
        let result = server.user_add("hey", 0_u128.to_be_bytes(), "").await;
        assert!(
            matches!(result, Err(UserAddErr::InvalidInput { username, password }) if username.is_none() && password.is_some())
        );

        let result = server.user_add("he", 0_u128.to_be_bytes(), "").await;
        assert!(
            matches!(result, Err(UserAddErr::InvalidInput { username, password }) if username.is_some() && password.is_some())
        );
    }

    // assert errors
    {
        let result = server
            .user_add("hey", 10_u128.to_be_bytes(), "inesognf042n0NR)TN09nnfw9")
            .await;
        assert!(matches!(result, Err(UserAddErr::InviteNotFound)));

        let _invite = server.invite_add("prime@heyadora.com").await.unwrap();
        let invite_key = server.invite_get_key("prime@heyadora.com").await;

        let result = server
            .user_add("he,y", invite_key, "inesognf042n0NR)TN09nnfw9")
            .await;
        assert!(matches!(result, Err(UserAddErr::InvalidInput { .. })));
    }

    // assert success - check if creates session
    {
        let _invite = server.invite_add("prime@heyadora.com").await.unwrap();
        let invite_key = server.invite_get_key("prime@heyadora.com").await;

        let (_result, session_key) = server
            .user_add_with_session("prime", invite_key, "inesognf042n0NR)TN09nnfw9")
            .await;

        let _result = server
            .state
            .db
            .session_get_by_token(session_key)
            .await
            .unwrap();
    }

    // check if encrypted
    {
        use catsquad_shared::SessionTokenKind;

        let user = server
            .state
            .db
            .user_get_by_username(SessionTokenKind::None, "prime")
            .await
            .unwrap();
        assert_ne!(user.password, "hello1111111@1P");
    }
}

// use criterion::{Criterion, criterion_group, criterion_main};
// use mycrate::fibonacci;
// use std::hint::black_box;

// fn criterion_benchmark(c: &mut Criterion) {
//     c.bench_function("fib 20", |b| b.iter(|| fibonacci(black_box(20))));
// }

// criterion_group!(benches, criterion_benchmark);
// criterion_main!(benches);
//
