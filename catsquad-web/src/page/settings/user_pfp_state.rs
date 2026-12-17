use catsquad_client::{Client, Response, SchrodingersImage, Sender};
use catsquad_log::prelude::*;
use catsquad_shared::FileImageState;
use leptos::prelude::*;
use std::fmt::Debug;

pub struct UserPfpState<TSender>
where
    TSender: Sender + Debug + Clone,
    TSender::TResponse: Response + Debug,
{
    pub err_general: RwSignal<String>,
    pub pfp_hash: RwSignal<i64>,
    pub pfp_state: RwSignal<FileImageState>,
    pub client: StoredValue<Client<TSender>, LocalStorage>,
}

impl<TSender> Clone for UserPfpState<TSender>
where
    TSender: Sender + Debug + Clone + 'static,
    TSender::TResponse: Response + Debug,
{
    fn clone(&self) -> Self {
        Self {
            err_general: self.err_general.clone(),
            pfp_hash: self.pfp_hash.clone(),
            pfp_state: self.pfp_state.clone(),
            client: self.client.clone(),
        }
    }
}

impl<TSender> Copy for UserPfpState<TSender>
where
    TSender: Sender + Debug + Clone + 'static,
    TSender::TResponse: Response + Debug,
{
}

impl<TSender> UserPfpState<TSender>
where
    TSender: Sender + Debug + Clone + 'static,
    TSender::TResponse: Response + Debug,
{
    pub fn new(client: Client<TSender>) -> Self {
        Self {
            err_general: RwSignal::new(String::new()),
            pfp_hash: RwSignal::new(0),
            pfp_state: RwSignal::new(FileImageState::default()),
            client: StoredValue::new_local(client),
        }
    }

    pub fn new_with_state(
        client: Client<TSender>,
        pfp_hash: RwSignal<i64>,
        pfp_state: RwSignal<FileImageState>,
    ) -> Self {
        Self {
            err_general: RwSignal::new(String::new()),
            pfp_hash: pfp_hash,
            pfp_state,
            client: StoredValue::new_local(client),
        }
    }

    pub fn is_pfp_processing(&self) -> bool {
        let hash = self.pfp_hash.get_untracked();
        let state = self.pfp_state.get_untracked();
        let is_processing = state.is_processing();
        is_processing && hash != 0
    }

    pub fn is_pfp_ok(&self) -> bool {
        let hash = self.pfp_hash.get_untracked();
        let state = self.pfp_state.get_untracked();
        let is_ok = state.is_ok();
        is_ok && hash != 0
    }

    pub fn is_pfp_active(&self) -> bool {
        let hash = self.pfp_hash.get_untracked();
        let state = self.pfp_state.get_untracked();
        let is_active = state.is_active();
        is_active && hash != 0
    }

    pub async fn update_pfp_state(&self) {
        let client = self.client.get_value();
        let hash = self.pfp_hash.get_untracked();

        self.err_general.try_update(|v| v.clear());

        if self.is_pfp_active() {
            warn!("pfp is already updated");
            return;
        }

        let result = client
            .file_image_state_get_by_hash(hash)
            .send()
            .await
            .into_json()
            .await;

        match result {
            Ok(v) => {
                self.pfp_state.set(v.state);
            }
            Err(err) => {
                error!("pfp update internal server err {err}");
                self.err_general.try_set(err.to_string());
            }
        }
    }

    pub async fn update_pfp<TImage>(&self, image: TImage)
    where
        TImage: Into<SchrodingersImage>,
    {
        let Some(client) = self.client.try_get_value() else {
            return;
        };

        self.err_general.try_update(|v| v.clear());

        let result = client
            .user_update_pfp(vec![image])
            .send()
            .await
            .into_json()
            .await;

        match result {
            Ok(v) => {
                self.pfp_hash.try_set(v.hash);
                self.pfp_state.try_set(v.state);
            }
            Err(err) => {
                error!("pfp update internal server err {err}");
                self.err_general.try_set(err.to_string());
            }
        }
    }
}

// todo maybe test if errors get set

#[cfg(test)]
#[tokio::test]
async fn test_user_pfp_state() {
    use catsquad_api::{
        auth::create_auth_cookie_str, process_images::proccess_images_all,
        scan_images::scan_images_all,
    };
    use catsquad_shared::{FILE_IMAGE_THUMBNAIL_SIZE, uuid_to_str};
    use http::header;

    catsquad_log::init_log();
    let _owner = crate::init_owner();
    let server = catsquad_api::TestServer::new(0, "test_user_pfp_state").await;
    let input1_img = server.create_img_input(0).await;
    let storage_path = server.state.get_storage_path().await;

    let (_user1, session1) = server
        .user_add_full(
            "prime1",
            "prime1@heyadora.com",
            "235j4t49ngerigrog#IOTNOnfo",
        )
        .await;

    server
        .inject_header(
            header::COOKIE,
            create_auth_cookie_str(uuid_to_str(session1)),
        )
        .await;

    let pfp_state = UserPfpState::new(server.client.clone());

    assert_eq!(pfp_state.pfp_hash.get_untracked(), 0);
    assert_eq!(
        pfp_state.pfp_state.get_untracked(),
        FileImageState::default()
    );

    pfp_state
        .update_pfp(input1_img.saved_path.to_str().unwrap())
        .await;

    assert_eq!(pfp_state.pfp_hash.get_untracked(), input1_img.hash);
    assert_eq!(
        pfp_state.pfp_state.get_untracked(),
        FileImageState::default()
    );

    pfp_state.update_pfp_state().await;

    assert_eq!(pfp_state.pfp_hash.get_untracked(), input1_img.hash);
    assert_eq!(
        pfp_state.pfp_state.get_untracked(),
        FileImageState::default()
    );

    proccess_images_all(
        0,
        server.state.db.clone(),
        storage_path.clone(),
        FILE_IMAGE_THUMBNAIL_SIZE,
    )
    .await
    .unwrap();

    pfp_state.update_pfp_state().await;

    assert_eq!(pfp_state.pfp_hash.get_untracked(), input1_img.hash);
    assert_eq!(
        pfp_state.pfp_state.get_untracked(),
        FileImageState::Scanning
    );

    scan_images_all(
        0,
        server.state.db.clone(),
        server.ort_session.clone(),
        storage_path.clone(),
        1.0,
        1.0,
    )
    .await
    .unwrap();

    pfp_state.update_pfp_state().await;

    assert_eq!(pfp_state.pfp_hash.get_untracked(), input1_img.hash);
    assert_eq!(pfp_state.pfp_state.get_untracked(), FileImageState::Active);
}
