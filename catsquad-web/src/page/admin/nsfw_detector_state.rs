use catsquad_client::{Client, Response, Sender};
use catsquad_log::prelude::*;
use catsquad_shared::{RoleRes, RoleValue};
use leptos::prelude::*;
use std::fmt::Debug;

#[derive(Debug, Clone)]
pub struct NsfwDetectorState<TSender>
where
    TSender: Sender + Debug + Clone + 'static,
    TSender::TResponse: Response + Debug,
{
    pub err_general: RwSignal<String>,

    pub nsfw_score: RwSignal<f32>,
    pub sfw_score: RwSignal<f32>,

    pub client: StoredValue<Client<TSender>, LocalStorage>,
}

impl<TSender> Copy for NsfwDetectorState<TSender>
where
    TSender: Sender + Debug + Clone + 'static,
    TSender::TResponse: Response + Debug,
{
}

impl<TSender> NsfwDetectorState<TSender>
where
    TSender: Sender + Debug + Clone + 'static,
    TSender::TResponse: Response + Debug,
{
    pub fn new(client: Client<TSender>) -> Self {
        Self {
            err_general: RwSignal::new(String::new()),

            nsfw_score: RwSignal::new(0.0),
            sfw_score: RwSignal::new(0.0),

            client: StoredValue::new_local(client),
        }
    }

    pub async fn init(&self) {
        let client = self.client.get_value();

        self.err_general.update(|v| v.clear());

        let result = client
            .nsfw_detector_get_thresholds()
            .send()
            .await
            .into_json()
            .await;

        let thresholds = match result {
            Ok(v) => v,
            Err(err) => {
                error!("{}", err);
                self.err_general.set(err.to_string());
                return;
            }
        };

        self.nsfw_score.set(thresholds.nsfw_score);
        self.sfw_score.set(thresholds.sfw_score);
    }

    pub async fn update(&self, nsfw_score: f32, sfw_score: f32) {
        let client = self.client.get_value();

        self.err_general.update(|v| v.clear());

        let result = client
            .nsfw_detector_update_thresholds(nsfw_score, sfw_score)
            .send()
            .await
            .into_json()
            .await;

        match result {
            Ok(_) => (),
            Err(err) => {
                error!("{}", err);
                self.err_general.set(err.to_string());
                return;
            }
        };

        self.nsfw_score.set(nsfw_score);
        self.sfw_score.set(sfw_score);
    }
}

#[cfg(test)]
#[tokio::test]
async fn test_nsfw_detector_state() {
    // TODO test errors
    use catsquad_api::{TestServer, auth::create_auth_cookie_str};
    use catsquad_shared::uuid_to_str;
    use http::header;

    init_log();

    let _owner = crate::init_owner();
    let server = TestServer::new(0, "test_nsfw_detector_state").await;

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
    server.admin("prime0").await;
    server
        .inject_header(header::COOKIE, create_auth_cookie_str(uuid_to_str(token0)))
        .await;

    server
        .nsfw_detector_update_thresholds(0.9, 0.8, token0)
        .await
        .unwrap();

    let nsfw_detector_state = NsfwDetectorState::new(server.client.clone());

    // assert success init
    {
        nsfw_detector_state.init().await;

        let nsfw_score = nsfw_detector_state.nsfw_score.get_untracked();
        let sfw_score = nsfw_detector_state.sfw_score.get_untracked();

        assert_eq!((nsfw_score, sfw_score), (0.9, 0.8));
    }

    // assert success update
    {
        nsfw_detector_state.update(0.5, -1.0).await;

        let nsfw_score = nsfw_detector_state.nsfw_score.get_untracked();
        let sfw_score = nsfw_detector_state.sfw_score.get_untracked();

        assert_eq!((nsfw_score, sfw_score), (0.5, -1.0));
    }

    // assert success init again
    {
        nsfw_detector_state.init().await;

        let nsfw_score = nsfw_detector_state.nsfw_score.get_untracked();
        let sfw_score = nsfw_detector_state.sfw_score.get_untracked();

        assert_eq!((nsfw_score, sfw_score), (0.5, -1.0));
    }
}
