use catsquad_client::{Client, Response, Sender};
use catsquad_log::prelude::*;
use catsquad_shared::{FileImageSearch, Uuid};
use leptos::prelude::*;
use std::fmt::Debug;

#[derive(Debug, Clone)]
pub struct ImagesState<TSender>
where
    TSender: Sender + Debug + Clone + 'static,
    TSender::TResponse: Response + Debug,
{
    pub err_general: RwSignal<String>,
    pub images: RwSignal<Vec<FileImageSearch>>,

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
            check_all: RwSignal::new(false),
            checked_images: RwSignal::new(Vec::new()),
            client: StoredValue::new_local(client),
        }
    }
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
        let client = self.client.get_value();

        self.err_general.update(|v| v.clear());

        let result = client.file_image_search().send().await.into_json().await;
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
}

#[cfg(test)]
#[tokio::test]
async fn test_images_search() {
    use catsquad_api::TestServer;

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
        assert_eq!(imgs[0].hash, img0.hash);
    }
}
