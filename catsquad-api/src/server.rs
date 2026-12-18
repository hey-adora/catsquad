use crate::{
    api::{self, assets::index_404},
    auth::{auth_middleware, auth_optional_middleware},
    process_images::proccess_images_all,
    scan_images::{init_scan_model, scan_images_all},
    server::promote_admin::promote_admin,
    state::AppState,
};
use axum::{
    Router,
    extract::DefaultBodyLimit,
    middleware,
    routing::{delete, get, patch, post},
};
use axum_client_ip::ClientIpSource;
use catsquad_log::prelude::*;
use catsquad_shared::{self as cs, DEFAULT_GLOBAL_MAX_UPLOAD_SIZE, FILE_IMAGE_THUMBNAIL_SIZE};
use std::{net::SocketAddr, sync::Arc, time::Duration};
use tokio::sync::RwLock;

pub mod promote_admin;

pub async fn server() {
    let state = AppState::local().await;
    let assets_path = state.get_assets_path().await;
    let addr = state.get_bind().await;
    info!("starting server {addr}");

    let ort_session = init_scan_model(assets_path).await;
    let ort_session = Arc::new(RwLock::new(ort_session));

    let listener = tokio::net::TcpListener::bind(addr).await.unwrap();

    let app = app(state.clone()).await;

    let _ = promote_admin(state.clone()).await;

    let proccess_files = tokio::spawn({
        let app_state = state.clone();
        let db = app_state.db.clone();
        let storage_path = app_state.get_storage_path().await;
        let ort_session = ort_session.clone();

        async move {
            let mut interval = tokio::time::interval(Duration::from_secs(1));

            let mut interval_delay = async move || {
                tokio::time::sleep(std::time::Duration::from_secs(1)).await;
                interval.tick().await;
            };

            loop {
                // TODO make this queue maybe
                // trace!("proccess thread waiting...");

                tokio::select! {
                    _ = tokio::signal::ctrl_c() => {
                        break;
                    },
                    _ = interval_delay() => {},
                };

                let time = app_state.get_time_micro();
                let (nsfw_score, sfw_score) = app_state.get_nsfw_detector_threshold().await;

                info!("one");
                // proccess images
                {
                    let result = proccess_images_all(
                        time,
                        db.clone(),
                        storage_path.clone(),
                        FILE_IMAGE_THUMBNAIL_SIZE,
                    )
                    .await;
                    if let Err(err) = result {
                        error!("{err}");
                    }
                }
                info!("two");

                // TODO spawn blocking
                // scan images
                {
                    let result = scan_images_all(
                        time,
                        db.clone(),
                        ort_session.clone(),
                        storage_path.clone(),
                        nsfw_score,
                        sfw_score,
                    )
                    .await;
                    if let Err(err) = result {
                        error!("{err}");
                    }
                }
                info!("three");
            }
        }
    });

    let shutdown = async {
        proccess_files.await.unwrap();
        info!("Shutting down...");
    };

    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .with_graceful_shutdown(shutdown)
    .await
    .unwrap();
}

pub async fn app(state: AppState) -> Router {
    let router_web = Router::new()
        .route(catsquad_shared::LINK_WEB_INDEX, get(api::assets::index))
        .route(catsquad_shared::LINK_WEB_REGISTER, get(api::assets::index))
        .route(catsquad_shared::LINK_WEB_LOGIN, get(api::assets::index))
        .route(catsquad_shared::LINK_WEB_UPLOAD, get(api::assets::index))
        .route(catsquad_shared::LINK_WEB_SETTINGS, get(api::assets::index))
        .route(catsquad_shared::LINK_WEB_PROFILE, get(api::assets::index))
        .route(catsquad_shared::LINK_WEB_POST, get(api::assets::index))
        .route(catsquad_shared::LINK_WEB_FOLLOWED, get(api::assets::index))
        .route(catsquad_shared::LINK_WEB_ADMIN, get(api::assets::index));

    let router_assets = Router::new()
        .route(catsquad_shared::LINK_WEB_CSS, get(api::assets::css))
        .route(catsquad_shared::LINK_WEB_WASM, get(api::assets::wasm))
        .route(catsquad_shared::LINK_WEB_JS, get(api::assets::js))
        .route(catsquad_shared::LINK_WEB_FAVICON, get(api::assets::favicon))
        .route(catsquad_shared::LINK_WEB_FONT_HI, get(api::assets::font_hi))
        .route(
            catsquad_shared::LINK_WEB_FONT_LUCKY,
            get(api::assets::font_lucky),
        );

    let mut test_backdoors = Router::new();

    #[cfg(feature = "test_backdoors")]
    {
        test_backdoors = test_backdoors.route(
            catsquad_shared::TEST_BACKDOOR_LINK_API_EMAIL_SENT_GET_ALL,
            get(api::test_backdoor_email_sent_get_all),
        );
    }

    let router_public = Router::new()
        .route(
            catsquad_shared::LINK_API_POST_FILE_STATE_GET_BY_HASH,
            get(api::file_image_state_get_by_hash),
        )
        .route(
            catsquad_shared::LINK_API_SESSION_ADD,
            post(api::session_add),
        )
        .route(catsquad_shared::LINK_API_USER_ADD, post(api::user_add))
        .route(catsquad_shared::LINK_API_INVITE_ADD, post(api::invite_add))
        .route(
            catsquad_shared::LINK_API_INVITE_GET_BY_KEY,
            get(api::invite_get_by_id),
        )
        .route(
            catsquad_shared::LINK_API_ROLE_GET_ALL,
            get(api::role_get_all),
        )
        .layer(ClientIpSource::ConnectInfo.into_extension());

    let api_router_upload = Router::new()
        .route(
            catsquad_shared::LINK_API_POST_UPDATE_FILE_ADD,
            post(api::post_update_image_add),
        )
        .layer(DefaultBodyLimit::max(DEFAULT_GLOBAL_MAX_UPLOAD_SIZE))
        .route_layer(middleware::from_fn_with_state(
            state.clone(),
            auth_middleware,
        ));

    let router_optionanl_auth = Router::new()
        .route(
            catsquad_shared::LINK_API_CONFIRM_TOKEN_PASSWORD_CHANGE_ADD,
            post(api::confirm_token_password_change_add),
        )
        .route(
            catsquad_shared::LINK_API_USER_UPDATE_PASSWORD_BY_TOKEN,
            post(api::user_update_password_by_token),
        )
        .route_layer(middleware::from_fn_with_state(
            state.clone(),
            auth_optional_middleware,
        ));

    let router_auth = Router::new()
        .route(catsquad_shared::LINK_API_FOLLOW_ADD, post(api::follow_add))
        .route(
            catsquad_shared::LINK_API_FOLLOW_REMOVE,
            delete(api::follow_remove),
        )
        .route(
            catsquad_shared::LINK_API_COMMENT_ADD,
            post(api::comment_add),
        )
        .route(
            catsquad_shared::LINK_API_COMMENT_UPDATE_TEXT,
            post(api::comment_update_text),
        )
        .route(
            catsquad_shared::LINK_API_COMMENT_REMOVE,
            post(api::comment_remove),
        )
        .route(catsquad_shared::LINK_API_POST_ADD, post(api::post_add))
        .route(
            catsquad_shared::LINK_API_POST_LIKE_ADD,
            post(api::post_like_add),
        )
        .route(
            catsquad_shared::LINK_API_POST_UPDATE_IMAGE_ORD,
            post(api::post_update_image_ord),
        )
        .route(
            catsquad_shared::LINK_API_POST_LIKE_REMOVE,
            post(api::post_like_remove),
        )
        .route(
            catsquad_shared::LINK_API_POST_LIKE_GET_BY_POST,
            get(api::post_like_get_by_post),
        )
        .route(
            catsquad_shared::LINK_API_POST_UPDATE_IMAGE_REMOVE,
            post(api::post_update_image_remove),
        )
        .route(
            catsquad_shared::LINK_API_POST_UPDATE_TAGS,
            post(api::post_update_tags),
        )
        .route(
            catsquad_shared::LINK_API_POST_UPDATE_STATE,
            post(api::post_update_state),
        )
        .route(
            catsquad_shared::LINK_API_POST_UPDATE_TITLE,
            post(api::post_update_title),
        )
        .route(
            catsquad_shared::LINK_API_POST_UPDATE_DESCRIPTION,
            post(api::post_update_description),
        )
        .route(
            catsquad_shared::LINK_API_EMAIL_CHANGE_GET_BY_ID,
            get(api::email_change_get_by_id),
        )
        .route(
            catsquad_shared::LINK_API_EMAIL_CHANGE_ADD,
            post(api::email_change_add),
        )
        .route(
            catsquad_shared::LINK_API_EMAIL_CHANGE_RESEND,
            post(api::email_change_resend),
        )
        .route(
            catsquad_shared::LINK_API_EMAIL_CHANGE_UPDATE_CURRENT_CONFIRM,
            post(api::email_change_update_current_confirm),
        )
        .route(
            catsquad_shared::LINK_API_EMAIL_CHANGE_UPDATE_NEW_ADD,
            post(api::email_change_update_new_add),
        )
        .route(
            catsquad_shared::LINK_API_EMAIL_CHANGE_UPDATE_NEW_CONFIRM,
            post(api::email_change_update_new_confirm),
        )
        .route(
            catsquad_shared::LINK_API_EMAIL_CHANGE_UPDATE_FINISH,
            post(api::email_change_update_finish),
        )
        .route(
            catsquad_shared::LINK_API_EMAIL_CHANGE_UPDATE_CANCEL,
            post(api::email_change_update_cancel),
        )
        .route(
            catsquad_shared::LINK_API_USER_UPDATE_USERNAME,
            post(api::user_update_username),
        )
        .route(
            catsquad_shared::LINK_API_USER_UPDATE_PFP,
            post(api::user_update_pfp),
        )
        .route(
            catsquad_shared::LINK_API_USER_UPDATE_SUPPORT,
            post(api::user_update_support),
        )
        .route(
            catsquad_shared::LINK_API_USER_UPDATE_ABOUTME,
            post(api::user_update_aboutme),
        )
        .route(
            catsquad_shared::LINK_API_USER_REMOVE_BY_TOKEN,
            delete(api::user_remove_by_token),
        )
        .route(
            catsquad_shared::LINK_API_USER_REMOVE_BY_USERNAMES,
            delete(api::user_remove_by_usernames),
        )
        .route(
            catsquad_shared::LINK_API_CONFIRM_TOKEN_USER_REMOVE_ADD,
            post(api::token_user_remove_add),
        )
        .route(
            catsquad_shared::LINK_API_SESSION_REMOVE,
            post(api::session_remove),
        )
        .route(
            catsquad_shared::LINK_API_USER_GET_BY_SESSION_KEY,
            get(api::user_get_by_session_token),
        )
        .route_layer(middleware::from_fn_with_state(
            state.clone(),
            auth_middleware,
        ));

    let router_advanced_auth = Router::new()
        .route(
            catsquad_shared::LINK_API_POST_REMOVE,
            delete(api::post_remove),
        )
        .route(cs::LINK_API_POST_GET_BY_ID, get(api::post_get_by_id))
        .route(
            cs::LINK_API_ROLE,
            post(api::role_add)
                .delete(api::role_remove)
                .patch(api::role_update_value),
        )
        .route(
            cs::LINK_API_USER_UPDATE_ROLES_BY_IDS,
            post(api::user_update_roles_by_ids),
        )
        .route(cs::LINK_API_USER_UPDATE_STATE, post(api::user_update_state))
        .route(cs::LINK_API_COMMENT_SEARCH, get(api::comment_search))
        .route(cs::LINK_API_IMAGE_SEARCH, get(api::file_image_search))
        .route(
            cs::LINK_API_IMAGE_SEARCH_PAGINATION,
            get(api::file_image_search_pagination),
        )
        .route(
            cs::LINK_API_FILE_IMAGE_UPDATE_STATE,
            patch(api::file_image_update_state),
        )
        .route(cs::LINK_API_IMAGE_REMOVE, delete(api::file_image_remove))
        .route(
            cs::LINK_API_FILE_IMAGE_BYTES_GET_BY_HASH,
            get(api::file_image_bytes_get_by_hash),
        )
        .route(
            cs::LINK_API_FILE_THUMBNAIL_BYTES_GET_BY_HASH,
            get(api::file_image_bytes_get_by_hash),
        )
        .route(
            cs::LINK_API_POST_IMAGE_BYTES_GET_BY_HASH,
            get(api::post_file_bytes_get_by_hash),
        )
        .route(
            cs::LINK_API_POST_THUMBNAIL_BYTES_GET_BY_HASH,
            get(api::post_thumbnail_bytes_get_by_hash),
        )
        .route(
            cs::LINK_API_USER_GET_BY_USERNAME,
            get(api::user_get_by_username),
        )
        .route(
            catsquad_shared::LINK_API_USER_PFP_GET_BYTES,
            get(api::user_pfp_get_bytes),
        )
        .route(catsquad_shared::LINK_API_POST_SEARCH, get(api::post_search))
        .route(catsquad_shared::LINK_API_USER_SEARCH, get(api::user_search))
        .route(
            catsquad_shared::LINK_API_USER_PAGINATION,
            get(api::user_pagination),
        )
        .route(
            catsquad_shared::LINK_API_NSFW_DETECTOR_THRESHOLDS,
            get(api::nsfw_detector_get_thresholds).patch(api::nsfw_detector_update_thresholds),
        );

    let app = Router::new()
        .merge(test_backdoors)
        .merge(api_router_upload)
        .merge(router_assets)
        .merge(router_web)
        .merge(router_public)
        .merge(router_auth)
        .merge(router_optionanl_auth)
        .merge(router_advanced_auth)
        .fallback(index_404)
        .with_state(state.clone());

    app
}

// async fn dir_to_mem(path: impl AsRef<str>) -> (Vec<String>, Vec<u8>) {
//     let output_paths = Vec::new();
//     let output_data = Vec::new();
//     let mut paths = fs::read_dir(path.as_ref()).await.unwrap();
//     loop {
//         let Some(path) = paths.next_entry().await.unwrap() else {
//             break;
//         };
//     }

//     (output_paths, output_data)
// }
