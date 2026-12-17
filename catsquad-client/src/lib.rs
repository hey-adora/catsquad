use catsquad_log::prelude::*;
use catsquad_shared::{
    self as cs, FileImage, FileImageState, Order, PostSearchParams, PostState, TimeRange, ToForm,
    UserPaginationRes, UserSearchParams, UserState, Uuid, link_relative_invite_get_by_key,
    link_relative_post_get_by_key, link_relative_post_remove, link_relative_post_search,
    uuid_to_str,
};
use http::{HeaderMap, HeaderName, StatusCode, header};
use std::{
    cell::{Cell, RefCell},
    fmt::{Debug, Display},
    marker::PhantomData,
    rc::Rc,
    sync::Arc,
};

mod sender;

#[cfg(feature = "axum_test")]
pub use sender::axum_test::AxumTestSender;

#[cfg(feature = "reqwest")]
pub use sender::reqwesty::ReqwestSender;

#[cfg(feature = "xml_http_request")]
pub use sender::xml_http_request::XMLSender;

#[derive(Clone)]
pub struct Client<TSender: Sender + Debug + Clone> {
    pub sender: TSender,
}

#[derive(Debug)]
pub struct Builder<TSender, TResult, TError>
where
    TSender: Sender + Debug,
    TSender::TResponse: Response + Debug,
    TResult: for<'a> serde::Deserialize<'a> + Debug,
    TError: for<'a> serde::Deserialize<'a> + Debug + Default,
{
    pub sender: TSender,
    pub params: SenderParams,
    phantom: PhantomData<(TResult, TError)>,
}

pub trait Sender {
    type TResponse;
    fn send(&self, params: &SenderParams) -> impl Future<Output = Result<Self::TResponse, Error>>;
}

#[derive(Debug)]
pub struct ResponseContainer<TResult, TError, TResponse>
where
    TResult: for<'a> serde::Deserialize<'a> + Debug,
    TError: for<'a> serde::Deserialize<'a> + Debug + Default,
{
    pub request: SenderParams,
    pub response: Result<TResponse, Error>,
    phantom: PhantomData<(TResult, TError)>,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct UploadStats {
    pub total_bytes: u64,
    pub completed_bytes: u64,
    pub completed_precentage: u64,
    pub upload_speed_bytes: u64,
    pub upload_accumulator: u64,
    pub updated_at: u128,
    pub rate_speed_ns: u128,
}

impl UploadStats {
    pub fn new(rate_speed_ns: u128) -> Self {
        // let completed_precentage = ((completed_bytes as f64 / total_bytes as f64) * 100.0) as u64;
        Self {
            total_bytes: 0,
            completed_bytes: 0,
            completed_precentage: 0,
            upload_speed_bytes: 0,
            upload_accumulator: 0,
            updated_at: 0,
            rate_speed_ns,
        }
    }

    pub fn set_total(&mut self, total_bytes: u64) {
        self.total_bytes = total_bytes;
    }

    pub fn update_by_completed_bytes(&mut self, time: u128, completed_bytes: u64) {
        let completed_diff = completed_bytes.saturating_sub(self.completed_bytes);

        // percentage
        {
            self.completed_bytes = completed_bytes;
            let completed_percentage = (completed_bytes as f64 / self.total_bytes as f64) * 100.0;
            let completed_precentage = if completed_percentage.is_finite() {
                completed_percentage as u64
            } else {
                0
            };
            self.completed_precentage = completed_precentage;
        }

        // speed
        {
            let time_diff = time.saturating_sub(self.updated_at);
            trace!("{time_diff}");
            if time_diff >= self.rate_speed_ns {
                trace!("swapping the accumulator");
                self.upload_speed_bytes = self.upload_accumulator;
                self.upload_accumulator = completed_diff;
                self.updated_at = time;
            } else {
                trace!("adding to accumulator");
                self.upload_accumulator += completed_diff;
            }
        }
    }
}

// impl From<web_sys::ProgressEvent> for ProgressEvent {
//     fn from(value: web_sys::ProgressEvent) -> Self {
//         //value.loaded() as u64,
//         Self::new(value.total() as u64)
//     }
// }

#[test]
fn test_progress_event() {
    init_log();

    let mut event = UploadStats::new(1);
    event.set_total(20);
    event.update_by_completed_bytes(0, 10);
    assert_eq!(event.completed_bytes, 10);
    assert_eq!(event.total_bytes, 20);
    assert_eq!(event.completed_precentage, 50);
    assert_eq!(event.upload_speed_bytes, 0);
    assert_eq!(event.upload_accumulator, 10);
    assert_eq!(event.updated_at, 0);
    assert_eq!(event.rate_speed_ns, 1);
    event.update_by_completed_bytes(1, 20);
    assert_eq!(event.completed_bytes, 20);
    assert_eq!(event.total_bytes, 20);
    assert_eq!(event.completed_precentage, 100);
    assert_eq!(event.upload_speed_bytes, 10);
    assert_eq!(event.upload_accumulator, 10);
    assert_eq!(event.updated_at, 1);
    assert_eq!(event.rate_speed_ns, 1);
}

#[derive(Clone)]
pub struct SenderParams {
    pub path: String,
    pub method: Method,
    pub body: Body,
    pub headers: Vec<(HeaderName, String)>,
    // pub on_progress: Option<Arc<RwLock<dyn FnMut()>>>,
    // pub upload_stats: Rc<> ,
    pub on_progress: Option<Rc<RefCell<dyn FnMut(UploadStats)>>>,
}

impl Debug for SenderParams {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SenderParams")
            .field("path", &self.path)
            .field("method", &self.method)
            .field("body", &self.body)
            .field("headers", &self.headers)
            .finish()
    }
}

impl Default for SenderParams {
    fn default() -> Self {
        Self {
            path: String::default(),
            method: Method::default(),
            // upload_stats: ProgressStats::default(),
            body: Body::None,
            headers: Vec::new(),
            on_progress: None,
        }
    }
}

#[derive(thiserror::Error, Debug, Clone, PartialEq)]
pub enum Error {
    #[error("serialization failed {0}")]
    Serialize(String),

    #[error("deserialization failed {0}")]
    Deserialization(String),

    #[error("req send failed {0}")]
    Send(String),
}

#[derive(
    Debug,
    Default,
    Clone,
    PartialEq,
    PartialOrd,
    serde::Serialize,
    serde::Deserialize,
    strum::EnumString,
    strum::Display,
    strum::EnumIter,
    strum::EnumIs,
)]
#[strum(serialize_all = "UPPERCASE")]
pub enum Method {
    #[default]
    Get,
    Post,
    Delete,
    Patch,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Body {
    None,
    Form(String),
    MultipartForm(Vec<(String, BodyField)>),
}

#[derive(Debug, Clone, PartialEq)]
pub enum BodyField {
    File(SchrodingersImage),
    Text(String),
    Bytes(Vec<u8>),
}

#[derive(Debug, Clone, PartialEq)]
pub enum SchrodingersImage {
    FilePath(String),
    WebFile(web_sys::File),
}

impl SchrodingersImage {
    pub fn into_file_path(self) -> String {
        match self {
            SchrodingersImage::FilePath(v) => v,
            SchrodingersImage::WebFile(_) => panic!("trying to run web stuff on non-web stuff"),
        }
    }

    pub fn into_web_file(self) -> web_sys::File {
        match self {
            SchrodingersImage::FilePath(_) => panic!("trying to run non-web stuff on web stuff"),
            SchrodingersImage::WebFile(v) => v,
        }
    }
}

impl From<web_sys::File> for SchrodingersImage {
    fn from(value: web_sys::File) -> Self {
        SchrodingersImage::WebFile(value)
    }
}

impl From<String> for SchrodingersImage {
    fn from(value: String) -> Self {
        SchrodingersImage::FilePath(value)
    }
}

impl From<&str> for SchrodingersImage {
    fn from(value: &str) -> Self {
        SchrodingersImage::FilePath(value.to_string())
    }
}

pub trait Response {
    fn get_status(&self) -> StatusCode;
    fn get_headers(&self) -> HeaderMap;
    fn into_bytes(self) -> impl Future<Output = Result<Vec<u8>, Error>>;
}

impl<TResult, TError, TResponse> ResponseContainer<TResult, TError, TResponse>
where
    TResult: for<'a> serde::Deserialize<'a> + Debug,
    TError: for<'a> serde::Deserialize<'a> + Debug + Default,
    TResponse: Response + Debug,
{
    pub fn new(req: SenderParams, res: Result<TResponse, Error>) -> Self {
        Self {
            request: req,
            response: res,
            phantom: PhantomData,
        }
    }

    pub fn get_status(&self) -> Option<StatusCode> {
        self.response.as_ref().map(|v| v.get_status().clone()).ok()
    }

    pub fn get_headers(&self) -> Option<HeaderMap> {
        self.response.as_ref().map(|v| v.get_headers().clone()).ok()
    }

    pub async fn into_bytes(self) -> Result<Vec<u8>, TError> {
        let path = self.request.path;
        let method = self.request.method;
        let res = self.response.map_err(|_err| TError::default())?;
        let status_code = res.get_status();

        let bytes = res
            .into_bytes()
            .await
            .inspect_err(|err| error!("client err getting bytes {err}"))
            .map_err(|_err| TError::default())?;

        if status_code != StatusCode::OK {
            let raw_str = String::from_utf8_lossy(&bytes);
            let res = serde_json::from_slice::<Result<Vec<u8>, TError>>(&bytes)
                .inspect_err(|err| error!("client err parsing to json {err}"))
                .map_err(|_err| TError::default());

            debug!(
                "CLIENT RECV {} {}\n{}\n{}\n{:#?}",
                method, status_code, path, raw_str, res
            );

            let res = res?;

            return res;
        }

        debug!("CLIENT RECV {} {}\n{}", method, status_code, path);

        Ok(bytes)
    }

    pub async fn into_json(self) -> Result<TResult, TError> {
        let path = self.request.path;
        let method = self.request.method;
        let res = self.response.map_err(|_err| TError::default())?;
        let status_code = res.get_status();

        let res_debug_info = format!("{res:#?}");

        let bytes = res
            .into_bytes()
            .await
            .inspect_err(|err| error!("client err getting bytes {err}, {res_debug_info}"))
            .map_err(|_err| TError::default())?;

        let raw_str = String::from_utf8_lossy(&bytes);
        let res = serde_json::from_slice::<Result<TResult, TError>>(&bytes)
            .inspect_err(|err| error!("client err parsing to json {err}, {res_debug_info}"))
            .map_err(|_err| TError::default());

        debug!(
            "CLIENT RECV {} {}\n{}\n{}\n{:#?}",
            method, status_code, path, raw_str, res
        );

        let res = res?;

        res
    }
}

impl<TSender, TResult, TError> Builder<TSender, TResult, TError>
where
    TSender: Sender + Debug,
    TSender::TResponse: Response + Debug,
    TResult: for<'a> serde::Deserialize<'a> + Debug,
    TError: for<'a> serde::Deserialize<'a> + Debug + Default,
{
    pub fn new(sender: TSender, params: SenderParams) -> Self {
        Self {
            sender,
            params,
            phantom: PhantomData,
        }
    }

    pub async fn send(self) -> ResponseContainer<TResult, TError, TSender::TResponse> {
        debug!("CLIENT SEND \n{}\n{:#?}", self.params.path, self.params);
        let res = self.sender.send(&self.params).await;
        ResponseContainer::new(self.params, res)
    }

    pub fn on_progress(mut self, f: impl FnMut(UploadStats) + 'static) -> Self {
        self.params.on_progress = Some(Rc::new(RefCell::new(f)));

        // self.params.headers.push((name, value.into()));
        self
    }

    // .header_add()
    pub fn header_add(mut self, name: header::HeaderName, value: impl Into<String>) -> Self {
        self.params.headers.push((name, value.into()));
        self
    }

    // pub fn auth_add(mut self, token: Uuid) -> Self {
    //     self.header_add(header::COOKIE, create_auth_cookie_str(uuid_to_str(token)))
    // }

    pub fn header_remove(mut self, name: header::HeaderName) -> Self {
        let pos = self.params.headers.iter().position(|v| v.0 == name);
        if let Some(pos) = pos {
            self.params.headers.remove(pos);
        }
        self
    }
}

impl<TSender> Client<TSender>
where
    TSender: Sender + Debug + Clone,
    TSender::TResponse: Response + Debug,
{
    pub fn new(sender: TSender) -> Self {
        Self { sender }
    }

    pub fn get<TResult, TError>(&self, link: impl Into<String>) -> Builder<TSender, TResult, TError>
    where
        TResult: for<'a> serde::Deserialize<'a> + Debug,
        TError: for<'a> serde::Deserialize<'a> + Debug + Default,
    {
        let params = SenderParams {
            path: link.into(),
            method: Method::Get,
            body: Body::None,
            ..Default::default()
        };
        let sender = self.sender.clone();
        Builder::new(sender, params)
    }

    pub fn delete_empty<TResult, TError>(
        &self,
        link: impl Into<String>,
    ) -> Builder<TSender, TResult, TError>
    where
        TResult: for<'a> serde::Deserialize<'a> + Debug,
        TError: for<'a> serde::Deserialize<'a> + Debug + Default,
    {
        let params = SenderParams {
            path: link.into(),
            method: Method::Delete,
            body: Body::None,
            ..Default::default()
        };
        let sender = self.sender.clone();
        Builder::new(sender, params)
    }

    pub fn delete_form<TReq, TResult, TError>(
        &self,
        link: impl Into<String>,
        req: TReq,
    ) -> Builder<TSender, TResult, TError>
    where
        TReq: serde::Serialize + Debug,
        TResult: for<'a> serde::Deserialize<'a> + Debug,
        TError: for<'a> serde::Deserialize<'a> + Debug + Default,
    {
        let req = req
            .to_form()
            .inspect_err(|err| error!("serializing of\n{req:#?}\nfailed {err}"))
            .unwrap_or_default();
        let params = SenderParams {
            path: link.into(),
            method: Method::Delete,
            body: Body::Form(req),
            ..Default::default()
        };
        let sender = self.sender.clone();
        Builder::new(sender, params)
    }

    pub fn post_form<TReq, TResult, TError>(
        &self,
        link: impl Into<String>,
        req: TReq,
    ) -> Builder<TSender, TResult, TError>
    where
        TReq: serde::Serialize + Debug,
        TResult: for<'a> serde::Deserialize<'a> + Debug,
        TError: for<'a> serde::Deserialize<'a> + Debug + Default,
    {
        let req = req
            .to_form()
            .inspect_err(|err| error!("serializing of\n{req:#?}\nfailed {err}"))
            .unwrap_or_default();
        let params = SenderParams {
            path: link.into(),
            method: Method::Post,
            body: Body::Form(req),
            ..Default::default()
        };
        let sender = self.sender.clone();
        Builder::new(sender, params)
    }

    pub fn patch_form<TReq, TResult, TError>(
        &self,
        link: impl Into<String>,
        req: TReq,
    ) -> Builder<TSender, TResult, TError>
    where
        TReq: serde::Serialize + Debug,
        TResult: for<'a> serde::Deserialize<'a> + Debug,
        TError: for<'a> serde::Deserialize<'a> + Debug + Default,
    {
        let req = req
            .to_form()
            .inspect_err(|err| error!("serializing of\n{req:#?}\nfailed {err}"))
            .unwrap_or_default();
        let params = SenderParams {
            path: link.into(),
            method: Method::Patch,
            body: Body::Form(req),
            ..Default::default()
        };
        let sender = self.sender.clone();
        Builder::new(sender, params)
    }

    pub fn patch_empty<TResult, TError>(
        &self,
        link: impl Into<String>,
    ) -> Builder<TSender, TResult, TError>
    where
        TResult: for<'a> serde::Deserialize<'a> + Debug,
        TError: for<'a> serde::Deserialize<'a> + Debug + Default,
    {
        let params = SenderParams {
            path: link.into(),
            method: Method::Patch,
            body: Body::None,
            ..Default::default()
        };
        let sender = self.sender.clone();
        Builder::new(sender, params)
    }

    pub fn post_form_empty<TResult, TError>(
        &self,
        link: impl Into<String>,
    ) -> Builder<TSender, TResult, TError>
    where
        TResult: for<'a> serde::Deserialize<'a> + Debug,
        TError: for<'a> serde::Deserialize<'a> + Debug + Default,
    {
        let params = SenderParams {
            path: link.into(),
            method: Method::Post,
            body: Body::None,
            ..Default::default()
        };
        let sender = self.sender.clone();
        Builder::new(sender, params)
    }

    pub fn invite_add(
        &self,
        email: impl Into<String>,
    ) -> Builder<TSender, catsquad_shared::InviteRes, catsquad_shared::InviteAddErr> {
        let req = catsquad_shared::InviteAddReq {
            email: email.into(),
        }
        .to_form()
        .inspect_err(|err| error!("serializing failed {err}"))
        .unwrap_or_default();
        let params = SenderParams {
            path: cs::LINK_API_INVITE_ADD.to_string(),
            method: Method::Post,
            body: Body::Form(req),
            ..Default::default()
        };
        let sender = self.sender.clone();
        Builder::new(sender, params)
    }

    pub fn invite_get_by_key(
        &self,
        invite_key: Uuid,
    ) -> Builder<TSender, catsquad_shared::InviteGetByKeyRes, catsquad_shared::InviteGetByKeyErr>
    {
        let link = link_relative_invite_get_by_key(invite_key);
        let params = SenderParams {
            path: link,
            method: Method::Get,
            body: Body::None,
            ..Default::default()
        };
        let sender = self.sender.clone();
        Builder::new(sender, params)
    }

    pub fn user_add(
        &self,
        username: impl Into<String>,
        invite_key: Uuid,
        password: impl Into<String>,
    ) -> Builder<TSender, catsquad_shared::SensitiveUserRes, catsquad_shared::UserAddErr> {
        self.post_form(
            cs::LINK_API_USER_ADD,
            cs::UserAddReq {
                username: username.into(),
                password: password.into(),
                invite_token: invite_key,
            },
        )
        // let req =
        // .to_form()
        // .inspect_err(|err| error!("serializing failed {err}"))
        // .unwrap_or_default();
        // let params = SenderParams {
        //     path: cs::LINK_API_USER_ADD.to_string(),
        //     method: Method::Post,
        //     body: Body::Form(req),
        //     ..Default::default()
        // };
        // let sender = self.sender.clone();
        // Builder::new(sender, params)
    }

    pub fn user_update_pfp<F: Into<SchrodingersImage>>(
        &self,
        files: Vec<F>,
    ) -> Builder<TSender, cs::FileImage, cs::UserUpdatePfpErr> {
        let body = files
            .into_iter()
            .enumerate()
            .map(|(i, file)| (format!("file{i}"), BodyField::File(file.into())))
            .collect::<Vec<(String, BodyField)>>();

        let params = SenderParams {
            path: cs::link_relative_user_update_pfp().to_string(),
            method: Method::Post,
            body: Body::MultipartForm(body),
            ..Default::default()
        };
        let sender = self.sender.clone();
        Builder::new(sender, params)
    }

    pub fn user_update_state(
        &self,
        usernames: Vec<String>,
        new_state: UserState,
    ) -> Builder<TSender, Vec<cs::UserUpdateStateRes>, cs::UserUpdateStateErr> {
        self.post_form(
            cs::link_relative_api_user_update_state(),
            cs::UserUpdateStateReq {
                usernames,
                state: new_state,
            },
        )
    }

    pub fn user_update_username(
        &self,
        password: impl Into<String>,
        new_username: impl Into<String>,
    ) -> Builder<TSender, cs::UserUpdateUsernameRes, cs::UserUpdateUsernameErr> {
        self.post_form(
            cs::LINK_API_USER_UPDATE_USERNAME,
            cs::UserUpdateUsernameReq {
                password: password.into(),
                new_username: new_username.into(),
            },
        )
    }

    pub fn user_update_roles_by_ids(
        &self,
        username: impl Display,
        roles_ids: Vec<i64>,
    ) -> Builder<TSender, (), cs::UserUpdateRolesByIdsErr> {
        self.post_form(
            cs::link_relative_user_update_roles_by_ids(username),
            cs::UserUpdateRolesByIdsReq { roles_ids },
        )
    }

    pub fn user_update_support(
        &self,
        new_support: impl Into<String>,
    ) -> Builder<TSender, (), cs::UserUpdateSupportErr> {
        self.post_form(
            cs::LINK_API_USER_UPDATE_SUPPORT,
            cs::UserUpdateSupportReq {
                new_support: new_support.into(),
            },
        )
    }

    pub fn user_update_aboutme(
        &self,
        new_aboutme: impl Into<String>,
    ) -> Builder<TSender, (), cs::UserUpdateAboutmeErr> {
        self.post_form(
            cs::LINK_API_USER_UPDATE_ABOUTME,
            cs::UserUpdateAboutmeReq {
                new_aboutme: new_aboutme.into(),
            },
        )
    }

    pub fn user_remove_by_token(
        &self,
        token: Uuid,
    ) -> Builder<TSender, (), cs::UserRemoveByTokenErr> {
        self.delete_form(
            cs::LINK_API_USER_REMOVE_BY_TOKEN,
            cs::UserRemoveByTokenReq {
                confirm_token: token,
            },
        )
    }

    pub fn user_remove_by_usernames(
        &self,
        usernames: Vec<String>,
    ) -> Builder<TSender, (), cs::UserRemoveByUsernamesErr> {
        self.delete_form(
            cs::LINK_API_USER_REMOVE_BY_USERNAMES,
            cs::UserRemoveByUsernamesReq { usernames },
        )
    }

    pub fn post_add(
        &self,
        title: impl Into<String>,
        description: impl Into<String>,
        tags: impl Into<String>,
    ) -> Builder<TSender, catsquad_shared::PostRes, catsquad_shared::PostAddErr> {
        let req = catsquad_shared::PostAddReq {
            title: title.into(),
            description: description.into(),
            tags: tags.into(),
        }
        .to_form()
        .inspect_err(|err| error!("serializing failed {err}"))
        .unwrap_or_default();
        let params = SenderParams {
            path: cs::LINK_API_POST_ADD.to_string(),
            method: Method::Post,
            body: Body::Form(req),
            ..Default::default()
        };
        let sender = self.sender.clone();
        Builder::new(sender, params)
    }

    pub fn post_remove(
        &self,
        post_id: i64,
    ) -> Builder<TSender, (), catsquad_shared::PostRemoveErr> {
        self.delete_empty(link_relative_post_remove(post_id))
    }

    pub fn role_get_all(&self) -> Builder<TSender, Vec<cs::RoleRes>, cs::RoleGetAllErr> {
        self.get(cs::link_relative_role_get_all())
    }

    pub fn role_add(
        &self,
        role_name: impl Display,
        role_values: Vec<cs::RoleValue>,
    ) -> Builder<TSender, cs::RoleRes, cs::RoleAddErr> {
        self.post_form(
            cs::link_relative_role_add(role_name),
            cs::RoleAddReq { role_values },
        )
    }

    pub fn role_update_value(
        &self,
        role_id: i64,
        role_values: Vec<cs::RoleValue>,
    ) -> Builder<TSender, (), cs::RoleUpdateValueErr> {
        self.patch_form(
            cs::link_relative_role_update_value(role_id),
            cs::RoleUpdateValueReq { role_values },
        )
    }

    pub fn role_remove(&self, role_id: i64) -> Builder<TSender, (), cs::RoleRemoveErr> {
        self.delete_empty(cs::link_relative_role_remove(role_id))
    }

    pub fn follow_add(
        &self,
        user_username: impl Display,
    ) -> Builder<TSender, cs::FollowRes, cs::FollowAddErr> {
        self.post_form_empty(cs::link_relative_follow_add(user_username))
    }

    pub fn follow_remove(
        &self,
        user_username: impl Display,
    ) -> Builder<TSender, (), cs::FollowRemoveErr> {
        self.delete_empty(cs::link_relative_follow_remove(user_username))
    }

    pub fn post_like_add(
        &self,
        post_id: i64,
    ) -> Builder<TSender, catsquad_shared::PostLikeRes, catsquad_shared::PostLikeAddErr> {
        self.post_form(cs::LINK_API_POST_LIKE_ADD, cs::PostLikeAddReq { post_id })
    }

    pub fn post_like_remove(
        &self,
        post_id: i64,
    ) -> Builder<TSender, (), catsquad_shared::PostLikeRemoveErr> {
        self.post_form(
            cs::LINK_API_POST_LIKE_REMOVE,
            cs::PostLikeRemoveReq { post_id },
        )
    }

    pub fn post_like_get_by_post(
        &self,
        post_id: i64,
    ) -> Builder<TSender, bool, catsquad_shared::PostLikeRemoveErr> {
        self.get(cs::link_relative_post_like_get_by_post(post_id))
    }

    pub fn post_update_image_add<F: Into<SchrodingersImage>>(
        &self,
        post_id: i64,
        files: Vec<F>,
    ) -> Builder<TSender, cs::PostUpdateImageAddRes, catsquad_shared::PostUpdateImageAddErr> {
        let body = files
            .into_iter()
            .enumerate()
            .map(|(i, file)| (format!("file{i}"), BodyField::File(file.into())))
            .collect::<Vec<(String, BodyField)>>();

        let params = SenderParams {
            path: catsquad_shared::link_relative_post_update_file_add(post_id),
            method: Method::Post,
            body: Body::MultipartForm(body),
            ..Default::default()
        };
        let sender = self.sender.clone();
        Builder::new(sender, params)
    }

    pub fn post_update_image_remove(
        &self,
        post_id: i64,
        hash: i64,
    ) -> Builder<TSender, (), catsquad_shared::PostUpdateImageRemoveErr> {
        let req = catsquad_shared::PostUpdateImageRemoveReq { post_id, hash };
        trace!("input req {req:?}");
        let req = req
            .to_form()
            .inspect_err(|err| error!("serializing failed {err}"))
            .unwrap_or_default();

        let params = SenderParams {
            path: catsquad_shared::link_relative_post_update_file_remove().to_string(),
            method: Method::Post,
            body: Body::Form(req),
            ..Default::default()
        };
        let sender = self.sender.clone();
        Builder::new(sender, params)
    }

    pub fn post_update_image_ord(
        &self,
        post_id: i64,
        image_index_a: usize,
        image_index_b: usize,
    ) -> Builder<TSender, (), cs::PostUpdateImageOrdErr> {
        self.post_form(
            cs::link_relative_post_update_image_ord(),
            cs::PostUpdateImageOrdReq {
                post_id,
                image_index_a,
                image_index_b,
            },
        )
    }

    pub fn user_get_by_session_id(
        &self,
    ) -> Builder<TSender, catsquad_shared::SensitiveUserRes, catsquad_shared::UserGetBySessionKeyErr>
    {
        let params = SenderParams {
            path: cs::LINK_API_USER_GET_BY_SESSION_KEY.to_string(),
            method: Method::Get,
            body: Body::None,
            ..Default::default()
        };
        let sender = self.sender.clone();
        Builder::new(sender, params)
    }

    pub fn user_pfp_get_bytes(
        &self,
        username: impl Display,
    ) -> Builder<TSender, Vec<u8>, cs::UserPfpGetBytesErr> {
        self.get(cs::link_relative_user_pfp_get_bytes(username))
    }

    pub fn user_get_by_username(
        &self,
        username: impl Display,
    ) -> Builder<TSender, cs::UserGetRes, cs::UserGetByUsernameErr> {
        self.get(cs::link_relative_user_get_by_username(username))
    }

    pub fn user_search(
        &self,
        time: u64,
        limit: usize,
        offset: usize,
        range: TimeRange,
        order: Order,
        search_fields: cs::UserSearchFields,
        search_quary: impl Into<String>,
    ) -> Builder<TSender, Vec<cs::UserSearchRes>, cs::UserSearchErr> {
        self.get(cs::link_relative_user_search(UserSearchParams {
            time: Some(time),
            offset: Some(offset),
            range: Some(range),
            order: Some(order),
            limit: Some(limit),
            // search_fields: Some(search_fields),
            search_field_username: Some(search_fields.username),
            search_field_email: Some(search_fields.username),
            search_query: Some(search_quary.into()),
        }))
    }

    pub fn user_pagination(
        &self,
        time: u64,
        limit: usize,
        offset: usize,
        range: TimeRange,
        order: Order,
        search_fields: cs::UserSearchFields,
        search_quary: impl Into<String>,
    ) -> Builder<TSender, cs::UserPaginationRes, cs::UserPaginationErr> {
        self.get(cs::link_relative_user_pagination(UserSearchParams {
            time: Some(time),
            offset: Some(offset),
            range: Some(range),
            order: Some(order),
            limit: Some(limit),
            // search_fields: Some(search_fields),
            search_field_username: Some(search_fields.username),
            search_field_email: Some(search_fields.username),
            search_query: Some(search_quary.into()),
        }))
    }

    pub fn session_add(
        &self,
        email: impl Into<String>,
        password: impl Into<String>,
    ) -> Builder<TSender, catsquad_shared::SensitiveUserRes, catsquad_shared::SessionAddErr> {
        let req = catsquad_shared::SessionAddReq {
            email: email.into(),
            password: password.into(),
        }
        .to_form()
        .inspect_err(|err| error!("serializing failed {err}"))
        .unwrap_or_default();
        let params = SenderParams {
            path: cs::LINK_API_SESSION_ADD.to_string(),
            method: Method::Post,
            body: Body::Form(req),
            ..Default::default()
        };
        let sender = self.sender.clone();
        Builder::new(sender, params)
    }

    pub fn session_remove(
        &self,
    ) -> Builder<TSender, catsquad_shared::SessionRemoveRes, catsquad_shared::SessionRemoveErr>
    {
        self.post_form_empty(cs::LINK_API_SESSION_REMOVE)
    }

    pub fn post_update_title(
        &self,
        post_id: i64,
        new_title: impl Into<String>,
    ) -> Builder<TSender, (), catsquad_shared::PostUpdateTitleErr> {
        let req = catsquad_shared::PostUpdateTitleReq {
            post_id,
            new_title: new_title.into(),
        }
        .to_form()
        .inspect_err(|err| error!("serializing failed {err}"))
        .unwrap_or_default();
        let params = SenderParams {
            path: cs::LINK_API_POST_UPDATE_TITLE.to_string(),
            method: Method::Post,
            body: Body::Form(req),
            ..Default::default()
        };
        let sender = self.sender.clone();
        Builder::new(sender, params)
    }

    pub fn post_update_description(
        &self,
        post_id: i64,
        new_description: impl Into<String>,
    ) -> Builder<TSender, (), catsquad_shared::PostUpdateDescriptionErr> {
        let req = catsquad_shared::PostUpdateDescriptionReq {
            post_id,
            new_description: new_description.into(),
        }
        .to_form()
        .inspect_err(|err| error!("serializing failed {err}"))
        .unwrap_or_default();
        let params = SenderParams {
            path: cs::LINK_API_POST_UPDATE_DESCRIPTION.to_string(),
            method: Method::Post,
            body: Body::Form(req),
            ..Default::default()
        };
        let sender = self.sender.clone();
        Builder::new(sender, params)
    }

    pub fn post_update_tags(
        &self,
        post_id: i64,
        new_tags: impl Into<String>,
    ) -> Builder<TSender, (), catsquad_shared::PostUpdateTagsErr> {
        let req = catsquad_shared::PostUpdateTagsReq {
            post_id,
            new_tags: new_tags.into(),
        }
        .to_form()
        .inspect_err(|err| error!("serializing failed {err}"))
        .unwrap_or_default();
        let params = SenderParams {
            path: cs::LINK_API_POST_UPDATE_TAGS.to_string(),
            method: Method::Post,
            body: Body::Form(req),
            ..Default::default()
        };
        let sender = self.sender.clone();
        Builder::new(sender, params)
    }

    pub fn post_update_state(
        &self,
        post_id: i64,
        new_state: PostState,
    ) -> Builder<TSender, (), catsquad_shared::PostUpdateStateErr> {
        let req = catsquad_shared::PostUpdateStateReq {
            post_id,
            new_state: new_state.into(),
        }
        .to_form()
        .inspect_err(|err| error!("serializing failed {err}"))
        .unwrap_or_default();
        let params = SenderParams {
            path: cs::LINK_API_POST_UPDATE_STATE.to_string(),
            method: Method::Post,
            body: Body::Form(req),
            ..Default::default()
        };
        let sender = self.sender.clone();
        Builder::new(sender, params)
    }

    pub fn post_get_by_id(
        &self,
        post_id: i64,
    ) -> Builder<TSender, catsquad_shared::PostRes, catsquad_shared::PostGetByKeyErr> {
        let link = link_relative_post_get_by_key(post_id);
        let params = SenderParams {
            path: link,
            method: Method::Get,
            body: Body::None,
            ..Default::default()
        };
        let sender = self.sender.clone();
        Builder::new(sender, params)
    }

    pub fn file_image_state_get_by_hash(
        &self,
        // post_id: i64,
        file_hash: i64,
    ) -> Builder<TSender, cs::FileImageGetStateByHashRes, cs::FileImageStateGetByHashErr> {
        self.get(cs::link_relative_file_image_get_file_state_by_hash(
            file_hash,
        ))
    }

    pub fn file_image_bytes_get_by_hash(
        &self,
        file_hash: i64,
    ) -> Builder<TSender, Vec<u8>, cs::FileImageBytesGetByHashErr> {
        self.get(cs::link_relative_file_image_bytes_get_by_hash(file_hash))
    }

    pub fn file_image_update_state(
        &self,
        file_hash: i64,
        state: FileImageState,
    ) -> Builder<TSender, (), cs::FileImageUpdateStateErr> {
        self.patch_empty(cs::link_relative_file_image_update_state(file_hash, state))
    }

    pub fn file_image_remove(
        &self,
        file_hash: i64,
    ) -> Builder<TSender, (), cs::FileImageRemoveErr> {
        self.delete_empty(cs::link_relative_file_image_remove(file_hash))
    }

    pub fn file_thumbnail_bytes_get_by_hash(
        &self,
        file_hash: i64,
    ) -> Builder<TSender, Vec<u8>, cs::FileImageBytesGetByHashErr> {
        self.get(cs::link_relative_file_thumbnail_bytes_get_by_hash(
            file_hash,
        ))
    }

    pub fn post_file_bytes_get_by_hash(
        &self,
        post_id: i64,
        file_hash: i64,
    ) -> Builder<TSender, Vec<u8>, cs::PostImageBytesGetByHashErr> {
        self.get(cs::link_relative_post_image_bytes_get_by_hash(
            post_id, file_hash,
        ))
    }

    pub fn post_thumbnail_bytes_get_by_hash(
        &self,
        post_id: i64,
        file_hash: i64,
    ) -> Builder<TSender, Vec<u8>, cs::PostImageBytesGetByHashErr> {
        self.get(cs::link_relative_post_thumbnail_bytes_get_by_hash(
            post_id, file_hash,
        ))
    }

    pub fn file_image_search(
        &self,
        search: impl Into<String>,
        state: Option<FileImageState>,
        offset: usize,
        limit: usize,
        order: Order,
    ) -> Builder<TSender, Vec<cs::FileImageSearchRes>, cs::FileImageSearchErr> {
        let search = search.into();
        let state = state.map(|state| state.as_str().to_string());

        self.get(cs::link_relative_file_image_search(
            cs::FileImageSearchParams {
                search_query: if search.is_empty() {
                    None
                } else {
                    Some(search)
                },
                state,
                offset: Some(offset),
                limit: Some(limit),
                order: Some(order),
            },
        ))
    }

    pub fn file_image_search_pagination(
        &self,
        search: impl Into<String>,
        state: Option<FileImageState>,
    ) -> Builder<TSender, cs::FileImageSearchPaginationRes, cs::FileImageSearchPaginationErr> {
        let search = search.into();
        let state = state.map(|state| state.as_str().to_string());

        self.get(cs::link_relative_file_image_search_pagination(
            cs::FileImageSearchPaginationParams {
                search_query: if search.is_empty() {
                    None
                } else {
                    Some(search)
                },
                state,
            },
        ))
    }

    pub fn post_search(
        &self,
        tags: impl Into<String>,
        author_username: impl Into<String>,
        liked_by_username: impl Into<String>,
        followed_by_username: impl Into<String>,
        time: u64,
        limit: usize,
        range: TimeRange,
        order: Order,
    ) -> Builder<TSender, Vec<cs::PostSearchRes>, cs::PostSearchErr> {
        self.get(link_relative_post_search(cs::PostSearchParams {
            time: Some(time),
            range: Some(range),
            order: Some(order),
            limit: Some(limit),
            tags: Some(tags.into()),
            liked_by_username: Some(liked_by_username.into()),
            author_username: Some(author_username.into()),
            followed_by_username: Some(followed_by_username.into()),
        }))
    }

    pub fn email_change_add(
        &self,
    ) -> Builder<TSender, catsquad_shared::EmailChangeRes, catsquad_shared::EmailChangeAddErr> {
        self.post_form_empty(cs::LINK_API_EMAIL_CHANGE_ADD)
    }

    pub fn email_change_get_by_id(
        &self,
        email_change_id: Uuid,
    ) -> Builder<TSender, cs::EmailChangeRes, cs::EmailChangeGetByIdErr> {
        self.get(cs::link_relative_email_change_get_by_id(email_change_id))
    }

    pub fn email_change_resend(
        &self,
        email_change_id: Uuid,
    ) -> Builder<TSender, catsquad_shared::EmailChangeRes, catsquad_shared::EmailChangeResendErr>
    {
        self.post_form(
            cs::LINK_API_EMAIL_CHANGE_RESEND,
            catsquad_shared::EmailChangeResendReq {
                email_change_id: email_change_id.into(),
            },
        )
    }

    pub fn email_change_update_current_confirm(
        &self,
        email_change_id: Uuid,
        token: Uuid,
    ) -> Builder<TSender, (), catsquad_shared::EmailChangeUpdateCurrentConfirmErr> {
        self.post_form(
            cs::LINK_API_EMAIL_CHANGE_UPDATE_CURRENT_CONFIRM,
            catsquad_shared::EmailChangeUpdateCurrentConfirmReq {
                email_change_id: email_change_id.into(),
                token: token.into(),
            },
        )
    }

    pub fn email_change_update_new_add(
        &self,
        email_change_id: Uuid,
        new_email: impl Into<String>,
    ) -> Builder<
        TSender,
        catsquad_shared::EmailChangeRes,
        catsquad_shared::EmailChangeUpdateNewAddErr,
    > {
        self.post_form(
            cs::LINK_API_EMAIL_CHANGE_UPDATE_NEW_ADD,
            catsquad_shared::EmailChangeUpdateNewAddReq {
                email_change_id,
                new_email: new_email.into(),
            },
        )
    }

    pub fn email_change_update_new_confirm(
        &self,
        email_change_id: Uuid,
        token: Uuid,
    ) -> Builder<TSender, (), catsquad_shared::EmailChangeUpdateNewConfirmErr> {
        self.post_form(
            cs::LINK_API_EMAIL_CHANGE_UPDATE_NEW_CONFIRM,
            catsquad_shared::EmailChangeUpdateNewConfirmReq {
                email_change_id,
                token: token.into(),
            },
        )
    }

    pub fn email_change_update_finish(
        &self,
        email_change_id: Uuid,
    ) -> Builder<TSender, (), cs::EmailChangeUpdateFinishErr> {
        self.post_form(
            cs::LINK_API_EMAIL_CHANGE_UPDATE_FINISH,
            cs::EmailChangeUpdateFinishReq { email_change_id },
        )
    }

    pub fn email_change_update_cancel(
        &self,
        email_change_id: Uuid,
    ) -> Builder<TSender, (), cs::EmailChangeUpdateCancelErr> {
        self.post_form(
            cs::LINK_API_EMAIL_CHANGE_UPDATE_CANCEL,
            cs::EmailChangeUpdateCancelReq { email_change_id },
        )
    }

    pub fn confirm_token_password_change_add(
        &self,
        email: impl Into<String>,
    ) -> Builder<TSender, cs::ConfirmTokenPasswordChangeRes, cs::ConfirmTokenPasswordChangeAddErr>
    {
        self.post_form(
            cs::LINK_API_CONFIRM_TOKEN_PASSWORD_CHANGE_ADD,
            cs::ConfirmTokenPasswordChangeAddReq {
                email: email.into(),
            },
        )
    }

    pub fn confirm_token_user_remove_add(
        &self,
    ) -> Builder<TSender, cs::ConfirmTokenUserRemoveRes, cs::ConfirmTokenUserRemoveAddErr> {
        self.post_form_empty(cs::LINK_API_CONFIRM_TOKEN_USER_REMOVE_ADD)
    }

    pub fn user_update_password_by_token(
        &self,
        token: Uuid,
        new_password: impl Into<String>,
    ) -> Builder<TSender, cs::UserUpdatePasswordByTokenRes, cs::UserUpdatePasswordByTokenErr> {
        self.post_form(
            cs::LINK_API_USER_UPDATE_PASSWORD_BY_TOKEN,
            cs::UserUpdatePasswordByTokenReq {
                token,
                new_password: new_password.into(),
            },
        )
    }

    pub fn comment_add(
        &self,
        post_id: i64,
        comment_parent_id: i64,
        text: impl Into<String>,
    ) -> Builder<TSender, cs::CommentRes, cs::CommentAddErr> {
        self.post_form(
            cs::LINK_API_COMMENT_ADD,
            cs::CommentAddReq {
                post_id: post_id,
                comment_id: comment_parent_id,
                text: text.into(),
            },
        )
    }

    pub fn comment_update_text(
        &self,
        comment_id: i64,
        text: impl Into<String>,
    ) -> Builder<TSender, (), cs::CommentUpdateTextErr> {
        self.post_form(
            cs::LINK_API_COMMENT_UPDATE_TEXT,
            cs::CommentUpdateTextReq {
                comment_id,
                text: text.into(),
            },
        )
    }

    pub fn comment_remove(&self, comment_id: i64) -> Builder<TSender, (), cs::CommentRemoveErr> {
        self.post_form(
            cs::LINK_API_COMMENT_REMOVE,
            cs::CommentRemoveReq {
                comment_id: comment_id,
            },
        )
    }

    pub fn comment_search(
        &self,
        post_id: i64,
        comment_id: i64,
        time: u64,
        limit: usize,
        range: TimeRange,
        order: Order,
        flatten: bool,
    ) -> Builder<TSender, Vec<cs::CommentRes>, cs::CommentSearchErr> {
        self.get(cs::link_relative_comment_search(cs::CommentSearchParams {
            time,
            post_id,
            comment_id,
            limit,
            range,
            order,
            flatten,
        }))
    }

    pub fn nsfw_detector_get_thresholds(
        &self,
    ) -> Builder<TSender, cs::NsfwDetectorGetThresholdsRes, cs::NsfwDetectorGetThresholdsErr> {
        self.get(cs::LINK_API_NSFW_DETECTOR_THRESHOLDS)
    }

    pub fn nsfw_detector_update_thresholds(
        &self,
        nsfw_score: f32,
        sfw_score: f32,
    ) -> Builder<TSender, (), cs::NsfwDetectorUpdateThresholdsErr> {
        self.patch_form(
            cs::LINK_API_NSFW_DETECTOR_THRESHOLDS,
            cs::NsfwDetectorUpdateThresholdsReq {
                nsfw_score,
                sfw_score,
            },
        )
    }

    pub fn test_backdoor_email_sent_get_all(
        &self,
    ) -> Builder<TSender, Vec<cs::EmailSentRes>, cs::TestBackdoorEmailSentGetAllErr> {
        self.get(cs::TEST_BACKDOOR_LINK_API_EMAIL_SENT_GET_ALL)
    }
}
