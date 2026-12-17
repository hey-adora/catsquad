use catsquad_db::Db;
use catsquad_log::prelude::*;
use catsquad_shared::CONFIG_FILE_NAME;
use rand::distr::SampleString;
use std::{
    path::PathBuf,
    sync::{Arc, RwLock as SyncRwLock},
};
use tokio::fs;
use tokio::sync::RwLock as AsyncRwLock;
use url::Url;

use crate::{
    api_config::ApiConfig,
    assets::Assets,
    utils::{get_time_micro, get_time_ns},
};

#[derive(Clone, Debug)]
pub struct AppState {
    pub db: Db,
    pub assets: Arc<Assets>,
    pub keep_check_if_admin_promoted: Arc<SyncRwLock<bool>>,
    conf: Arc<AsyncRwLock<ApiConfig>>,
    conf_path: PathBuf,
    time: Option<Arc<SyncRwLock<u64>>>,
}

impl AppState {
    pub async fn mem(time: u64, test_db: &str) -> Self {
        let tmp_name = rand::distr::Alphanumeric.sample_string(&mut rand::rng(), 16);
        fs::create_dir_all(format!("/tmp/catsquad-dev/{tmp_name}/assets"))
            .await
            .unwrap();

        let conf_path: PathBuf = format!("/tmp/catsquad-dev/{tmp_name}/catsquad.conf").into();

        let conf = ApiConfig::new_with_path_override(
            conf_path.as_path(),
            format!("/tmp/catsquad-dev/{tmp_name}/db"),
            format!("/tmp/catsquad-dev/{tmp_name}/storage"),
            format!("/tmp/catsquad-dev/{tmp_name}/assets"),
            format!("/tmp/catsquad-dev/{tmp_name}/tmp"),
            // assets_path,
        )
        .await;

        let assets = Assets::mem();

        Self {
            db: Db::test_db(time, test_db).await,
            conf: Arc::new(AsyncRwLock::new(conf)),
            conf_path,
            keep_check_if_admin_promoted: Arc::new(SyncRwLock::new(true)),
            time: Some(Arc::new(SyncRwLock::new(time))),
            assets: Arc::new(assets),
        }
    }

    pub async fn local() -> Self {
        let conf_path: PathBuf = CONFIG_FILE_NAME.into();
        let conf = ApiConfig::new(conf_path.as_path()).await;

        let assets_path = std::env::var("CATSQUAD_WEB_LIB")
            .map(|v| PathBuf::from(v))
            .unwrap_or(conf.assets_path.clone());
        let assets = Assets::new(&assets_path).await;
        // let time = get_time_micro();
        error!("ADD AUTH TO DB");
        Self {
            db: Db::create(0, "catsquad1").await,
            conf: Arc::new(AsyncRwLock::new(conf)),
            conf_path,
            keep_check_if_admin_promoted: Arc::new(SyncRwLock::new(true)),
            time: None, // dont set time here, this is time overide, used only in tests
            assets: Arc::new(assets),
        }
    }

    pub fn set_time(&self, new_time: u64) {
        if let Some(time) = &self.time {
            *time.write().unwrap() = new_time;
        }
    }

    // pub fn get_time_ns(&self) -> u128 {
    //     if let Some(time) = &self.time {
    //         return *time.read().unwrap();
    //     }

    //     get_time_ns()
    // }

    pub fn get_time_micro(&self) -> u64 {
        if let Some(time) = &self.time {
            return *time.read().unwrap() as u64;
        }

        get_time_micro() as u64
    }

    // TODO remove all this un-needed async nonsense

    pub async fn set_nsfw_detector_threshold(&self, nsfw_score: f32, sfw_score: f32) {
        let mut config = self.conf.write().await;
        config.nsfw_detection_nsfw_threshold = nsfw_score;
        config.nsfw_detection_sfw_threshold = sfw_score;
    }

    /// returns (nsfw_score, sfw_score)
    pub async fn get_nsfw_detector_threshold(&self) -> (f32, f32) {
        let config = self.conf.read().await;
        (
            config.nsfw_detection_nsfw_threshold,
            config.nsfw_detection_sfw_threshold,
        )
    }

    pub async fn save_config(&self) {
        let config = self.conf.write().await;
        let conf_path = self.conf_path.as_path();
        config.save(conf_path).await;
    }

    pub fn set_keep_checking_if_admin_promoted(&self, state: bool) {
        *self.keep_check_if_admin_promoted.write().unwrap() = state;
    }

    pub fn get_keep_checking_if_admin_promoted(&self) -> bool {
        *self.keep_check_if_admin_promoted.write().unwrap()
    }

    pub async fn set_admin_username(&self, username: impl Into<String>) {
        self.conf.write().await.admin_username = username.into();
    }

    pub async fn get_admin_username(&self) -> String {
        self.conf.read().await.admin_username.clone()
    }

    pub async fn get_secret(&self) -> String {
        // TODO is this even used?
        self.conf.read().await.secret.clone()
    }

    pub async fn get_tmp_path(&self) -> PathBuf {
        self.conf.read().await.tmp_path.clone()
    }

    pub async fn get_storage_path(&self) -> PathBuf {
        self.conf.read().await.storage_path.clone()
    }

    pub async fn get_assets_path(&self) -> PathBuf {
        self.conf.read().await.assets_path.clone()
    }

    // pub async fn get_invite_expiration_ns(&self) -> u128 {
    //     self.conf.read().await.invite_expiration_micros
    // }

    pub async fn get_invite_expiration_micro(&self) -> u64 {
        self.conf.read().await.invite_expiration_micros
    }

    // pub async fn get_password_change_expiration_ns(&self) -> u128 {
    //     self.conf.read().await.password_change_expiration_micros
    // }

    pub async fn get_password_change_expiration_micro(&self) -> u64 {
        self.conf.read().await.password_change_expiration_micros
    }

    pub async fn get_user_remove_expiration_micro(&self) -> u64 {
        self.conf.read().await.user_remove_expiration_micros
    }

    pub async fn get_email_change_expiration_micro(&self) -> u64 {
        self.conf.read().await.email_change_expiration_micros
    }

    // pub async fn get_email_change_expiration_(&self) -> u128 {
    //     self.conf.read().await.email_change_expiration_ns
    // }

    pub async fn set_user_remove_expiration(&self, duration: u64) {
        self.conf.write().await.user_remove_expiration_micros = duration;
    }

    pub async fn set_email_change_expiration(&self, duration: u64) {
        self.conf.write().await.email_change_expiration_micros = duration;
    }

    pub async fn get_address(&self) -> Url {
        self.conf.read().await.address.clone()
    }

    pub async fn get_bind(&self) -> String {
        self.conf.read().await.bind.clone()
    }
}

#[cfg(test)]
#[tokio::test]
async fn test_save_config() {
    init_log();
    let server = crate::TestServer::new(0, "test_save_config").await;

    let scores = server.state.get_nsfw_detector_threshold().await;
    assert_eq!(scores, (1.0, 1.0));

    server.state.set_nsfw_detector_threshold(1.7, -0.2).await;

    let scores = server.state.get_nsfw_detector_threshold().await;
    assert_eq!(scores, (1.7, -0.2));

    server.state.save_config().await;

    let config_from_file = ApiConfig::new(server.state.conf_path).await;
    let scores = (
        config_from_file.nsfw_detection_nsfw_threshold,
        config_from_file.nsfw_detection_sfw_threshold,
    );
    assert_eq!(scores, (1.7, -0.2));
}
