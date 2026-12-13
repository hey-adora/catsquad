use anyhow::anyhow;
use catsquad_client::{Client, Response, Sender};
use catsquad_log::prelude::*;
use catsquad_shared::{FileImageSearchRes, FileImageState, Order};
use leptos::prelude::*;
use std::fmt::Debug;

#[derive(Debug, Clone)]
pub struct ImagesState<TSender>
where
    TSender: Sender + Debug + Clone + 'static,
    TSender::TResponse: Response + Debug,
{
    pub err_general: RwSignal<String>,
    pub images: RwSignal<Vec<FileImageSearchRes>>,

    pub page_total_rows: RwSignal<usize>,

    pub param_search: RwSignal<String>,
    pub param_state: RwSignal<Option<FileImageState>>,
    pub param_offset: RwSignal<usize>,
    pub param_limit: RwSignal<usize>,
    pub param_order: RwSignal<Order>,

    pub check_all: RwSignal<bool>,
    pub checked_images: RwSignal<Vec<i64>>,

    pub client: StoredValue<Client<TSender>, LocalStorage>,
}

impl<TSender> Copy for ImagesState<TSender>
where
    TSender: Sender + Debug + Clone + 'static,
    TSender::TResponse: Response + Debug,
{
}

impl<TSender> ImagesState<TSender>
where
    TSender: Sender + Debug + Clone + 'static,
    TSender::TResponse: Response + Debug,
{
    pub fn new(client: Client<TSender>) -> Self {
        Self {
            err_general: RwSignal::new(String::new()),
            images: RwSignal::new(Vec::new()),

            page_total_rows: RwSignal::new(0),

            param_search: RwSignal::new(String::new()),
            param_state: RwSignal::new(None),
            param_offset: RwSignal::new(0),
            param_limit: RwSignal::new(100),
            param_order: RwSignal::new(Order::ThreeTwoOne),

            check_all: RwSignal::new(false),
            checked_images: RwSignal::new(Vec::new()),
            client: StoredValue::new_local(client),
        }
    }

    //

    pub fn current_page(&self) -> usize {
        self.param_offset.get() / self.param_limit.get()
    }

    pub fn max_page(&self) -> usize {
        self.page_total_rows.get() / self.param_limit.get()
    }

    pub fn next_page(&self) {
        let limit = self.param_limit.get_untracked();
        self.param_offset.update(|offset| *offset += limit);
    }

    pub fn prev_page(&self) {
        let limit = self.param_limit.get_untracked();
        self.param_offset
            .update(|offset| *offset = offset.saturating_sub(limit));
    }

    pub fn is_first_page(&self) -> bool {
        self.param_offset.get() == 0
    }

    pub fn is_last_page(&self) -> bool {
        (self.param_limit.get() + self.param_offset.get()) >= self.page_total_rows.get()
    }

    //

    pub fn clear_checked(&self) {
        self.checked_images.update(|v| v.clear());
    }

    pub fn add_checked(&self, image_hash: i64) {
        self.checked_images.update(|v| v.push(image_hash));
    }

    // TODO maybe test this
    pub fn remove_checked(&self, image_hash: i64) {
        self.checked_images.update(|v| {
            let Some(pos) = v.iter().position(|v| *v == image_hash) else {
                return;
            };
            v.swap_remove(pos);
        });
    }

    pub fn get_checked_images(&self) -> Vec<i64> {
        if self.check_all.get() {
            self.images
                .with(|v| v.iter().map(|v| v.hash).collect::<Vec<i64>>())
        } else {
            self.checked_images.get()
        }
    }

    pub fn get_checked_images_untrcked(&self) -> Vec<i64> {
        if self.check_all.get_untracked() {
            self.images
                .with_untracked(|v| v.iter().map(|v| v.hash).collect::<Vec<i64>>())
        } else {
            self.checked_images.get_untracked()
        }
    }

    pub async fn init(&self) {
        self.get_pagination().await;
        self.get_rows().await;
    }

    pub async fn get_pagination(&self) {
        let client = self.client.get_value();
        let search = self.param_search.get_untracked();
        let state = self.param_state.get_untracked();

        self.err_general.update(|v| v.clear());

        let result = client
            .file_image_search_pagination(search, state)
            .send()
            .await
            .into_json()
            .await;

        let pagination = match result {
            Ok(v) => v,
            Err(err) => {
                error!("{}", err);
                self.err_general.set(err.to_string());
                return;
            }
        };

        self.page_total_rows.set(pagination.total_count);
    }

    pub async fn get_rows(&self) {
        let client = self.client.get_value();
        let search = self.param_search.get_untracked();
        let state = self.param_state.get_untracked();
        let offset = self.param_offset.get_untracked();
        let limit = self.param_limit.get_untracked();
        let order = self.param_order.get_untracked();

        self.err_general.update(|v| v.clear());

        let result = client
            .file_image_search(search, state, offset, limit, order)
            .send()
            .await
            .into_json()
            .await;
        let images = match result {
            Ok(v) => v,
            Err(err) => {
                error!("{}", err);
                self.err_general.set(err.to_string());
                return;
            }
        };

        self.images.set(images);
    }

    async fn update_state_req(&self, image_hash: i64, state: FileImageState) -> anyhow::Result<()> {
        let client = self.client.get_value();

        let result = client
            .file_image_update_state(image_hash, state)
            .send()
            .await
            .into_json()
            .await;

        match result {
            Ok(_) => (),
            Err(err) => {
                error!("{err}");
                return Err(anyhow!("{err}"));
            }
        }

        self.images.update(|imgs| {
            let Some(img) = imgs.iter_mut().find(|img| img.hash == image_hash) else {
                warn!(
                    "weird, missing img {image_hash} from the list, failed to set state {}",
                    state.as_str()
                );
                return;
            };
            img.state = state;
        });

        Ok(())
    }

    pub async fn remove_req(&self, image_hash: i64) -> anyhow::Result<()> {
        let client = self.client.get_value();

        let result = client
            .file_image_remove(image_hash)
            .send()
            .await
            .into_json()
            .await;

        match result {
            Ok(_) => (),
            Err(err) => {
                error!("{err}");
                return Err(anyhow!("{err}"));
            }
        }

        self.images.update(|imgs| {
            let Some(pos) = imgs.iter().position(|img| img.hash == image_hash) else {
                warn!("weird, missing img {image_hash} from the list",);
                return;
            };
            imgs.remove(pos);
        });

        self.checked_images.update(|hashes| {
            let Some(pos) = hashes.iter().position(|hash| *hash == image_hash) else {
                warn!("weird, missing img {image_hash} from the list",);
                return;
            };
            hashes.remove(pos);
        });

        Ok(())
    }

    pub async fn remove_selected(&self) {
        let hashes = self.get_checked_images_untrcked();
        let mut errors = String::new();

        self.err_general.update(|err| err.clear());

        for hash in hashes {
            let result = self.remove_req(hash).await;
            let err = match result {
                Ok(_) => continue,
                Err(err) => err,
            };
            errors.push_str(err.to_string().as_str());
        }

        if !errors.is_empty() {
            self.err_general.set(errors);
        }
    }

    pub async fn update_selected_state(&self, state: FileImageState) {
        let hashes = self.get_checked_images_untrcked();
        let mut errors = String::new();

        self.err_general.update(|err| err.clear());

        for hash in hashes {
            let result = self.update_state_req(hash, state).await;
            let err = match result {
                Ok(_) => continue,
                Err(err) => err,
            };
            errors.push_str(err.to_string().as_str());
        }

        if !errors.is_empty() {
            self.err_general.set(errors);
        }
    }
}

// TODO test pagination better
#[cfg(test)]
#[tokio::test]
async fn test_images_search() {
    use catsquad_api::TestServer;
    use catsquad_shared::SessionTokenKind;

    init_log();

    let _owner = crate::init_owner();
    let server = TestServer::new(0, "test_images_search").await;

    let create_user = async |i: usize| {
        server.state.set_time(i as u64);
        let (user, session) = server
            .user_add_full(
                format!("prime{i}"),
                format!("prime{i}@heyadora.com"),
                "235j4t49ngerigrog#IOTNOnfo",
            )
            .await;

        (user, session)
    };

    let (_user0, token0) = create_user(0).await;

    let post0 = server
        .post_add("title", "desc", "tags", token0)
        .await
        .unwrap();

    let img0 = server
        .post_update_image_add(post0.id, &["../assets/favicon.ico"], token0)
        .await
        .unwrap();

    server.admin("prime0").await;
    server.set_token(token0).await;

    let roles_state = ImagesState::new(server.client.clone());

    // assert init success
    {
        roles_state.init().await;
        let imgs = roles_state.images.get_untracked();
        let pagination_rows_count = roles_state.page_total_rows.get_untracked();
        let pagination_current_page = roles_state.current_page();

        assert_eq!(imgs[0].hash, img0.hash);
        assert_eq!(pagination_rows_count, 1);
        assert_eq!(pagination_current_page, 0);
    }

    // assert check all
    {
        let checked = roles_state.get_checked_images_untrcked();
        assert_eq!(checked.len(), 0);
        roles_state.check_all.set(true);
        let checked = roles_state.get_checked_images_untrcked();
        assert_eq!(checked.len(), 1);
        roles_state.check_all.set(false);
        let checked = roles_state.get_checked_images_untrcked();
        assert_eq!(checked.len(), 0);
    }

    // assert update state - nothing checked
    {
        roles_state
            .update_selected_state(FileImageState::Active)
            .await;

        let imgs = roles_state.images.get_untracked();
        assert_eq!(imgs[0].state, FileImageState::default());
    }

    // assert update state - one check
    {
        roles_state.add_checked(img0.hash);

        let checked_before = roles_state.checked_images.get_untracked();

        roles_state
            .update_selected_state(FileImageState::Active)
            .await;

        let checked_after = roles_state.checked_images.get_untracked();
        let imgs_after = roles_state.images.get_untracked();
        let img_after = server
            .state
            .db
            .file_image_get_by_hash(SessionTokenKind::Root, img0.hash)
            .await
            .unwrap();

        assert_eq!(checked_before, vec![img0.hash]);
        assert_eq!(checked_after, vec![img0.hash]);
        assert_eq!(imgs_after[0].state, FileImageState::Active);
        assert_eq!(img_after.state, FileImageState::Active);
    }

    // assert remove
    {
        roles_state.remove_selected().await;

        let imgs_after = roles_state.images.get_untracked();
        let img_after = server
            .state
            .db
            .file_image_get_by_hash(SessionTokenKind::Root, img0.hash)
            .await;

        assert_eq!(imgs_after.len(), 0);
        assert!(matches!(img_after, Err(_)));
    }
}
