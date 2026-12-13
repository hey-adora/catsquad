use super::api_gallery::{GalleryApi, GalleryContainerSize};
use crate::hook::{Intersection, IntersectionSwitch, ScrollCorrection, Spawner};
use crate::page::create_client;
use crate::page::post::post_like_state::{LikeState, PostLikeState};
use crate::{PageState, Pfp, SVGPawHollow};
use catsquad_log::prelude::*;
use catsquad_shared::{
    FileImage, FileImageState, PostSearchRes, PostState, RoleValue, UserState, link_relative_post,
    link_relative_post_image_bytes_get_by_hash, link_relative_profile_gallery,
};
use catsquad_web_utils::prelude::*;
use catsquad_web_utils::time::time_now_micro;
use leptos::{html::Div, prelude::*};
use leptos_router::NavigateOptions;
use leptos_router::hooks::{query_signal, query_signal_with_options};
use std::default::Default;
use std::fmt::{Debug, Display};
use std::time::Duration;
use web_sys::HtmlDivElement;

mod component_loading;
mod component_not_found;

use component_loading::Loading;
use component_not_found::NotFound;

pub fn vec_img_to_string<IMG: ResizableImage + Display>(imgs: &[IMG]) -> String {
    let mut output = String::new();

    for img in imgs {
        output += &format!("{},\n", img);
    }

    output
}

#[component]
pub fn Gallery(
    #[prop(default = 250)] row_height: u32,
    #[prop(optional, into)] author_username: Signal<String>,
    #[prop(optional, into)] liked_by_username: Signal<String>,
    #[prop(optional, into)] followed_by_username: Signal<String>,
    #[prop(optional, into)] class: Signal<String>,
) -> impl IntoView {
    let spawner = Spawner::new();
    let scroll_correction = ScrollCorrection::new();
    let gallery_api = GalleryApi::new(scroll_correction.clone());

    let test_id = RwSignal::new(0_usize);

    let gallery_ref = NodeRef::<Div>::new();
    let gallery_initialized = StoredValue::new_local(false);

    let top_intersector_switch = IntersectionSwitch::new();
    let down_intersector_switch = IntersectionSwitch::new();

    let nav_options = NavigateOptions {
        replace: true,
        ..Default::default()
    };

    // TODO add interval that fetches periodically to prevent froze/stuck gallery results

    let (get_query_scroll, set_query_scroll) =
        query_signal_with_options::<i32>("scroll", nav_options.clone());
    let (get_query_gallery_count, set_query_gallery_count) =
        query_signal_with_options::<usize>("img_count", nav_options.clone());
    let (get_query_direction, set_query_direction) =
        query_signal_with_options::<String>("direction", nav_options.clone());
    let (get_query_time, set_query_time) =
        query_signal_with_options::<u64>("time", nav_options.clone());
    let set_query_time = move |v: Option<u64>| {
        debug_data_push(
            "gallery_query_time",
            v.map(|v| v.to_string())
                .unwrap_or_else(|| "null".to_string()),
        );
        set_query_time.set(v);
    };
    let old_tags = StoredValue::new_local(String::new());
    let (get_query_tags, _set_query_tags) =
        query_signal_with_options::<String>("tags", nav_options);

    let set_gallery = move |width: u32, height: f64, bottom: bool, limit: usize, time: u64| {
        debug_data_push("set_gallery_param_limit", limit.to_string());

        let author_username = author_username.get_untracked();
        let liked_by_username = liked_by_username.get_untracked();
        let followed_by_username = followed_by_username.get_untracked();

        let tags = get_query_tags.get_untracked().unwrap_or_default();
        trace!("wheres my super suit?");

        spawner.spawn(async move {
            let client = create_client();

            let scroll = gallery_api
                .fetch_btm_or_top(
                    &client,
                    bottom,
                    limit,
                    GalleryContainerSize {
                        width,
                        height,
                        row_height,
                    },
                    time,
                    tags,
                    author_username,
                    liked_by_username,
                    followed_by_username,
                )
                .await;

            let first_img_time = gallery_api
                .items
                .with_untracked(|v| v.first().map(|v| v.created_at));
            let last_img_time = gallery_api
                .items
                .with_untracked(|v| v.last().map(|v| v.created_at));
            let imgs_len = gallery_api.items.with_untracked(|v| v.len());

            if imgs_len == 0 {
                test_id.update(|v| *v += 1);
            }

            set_query_direction.set(Some(if bottom { "down" } else { "up" }.to_string()));
            set_query_gallery_count.set(if imgs_len == 0 { None } else { Some(imgs_len) });
            trace!(
                "GALLERY ITEMS OMG {:#?} \n {first_img_time:?} {last_img_time:?}",
                gallery_api.items.get_untracked()
            );
            set_query_time(if bottom {
                first_img_time
            } else {
                last_img_time
            });
        });
    };

    let set_scroll_top = move |gallery_elm: &HtmlDivElement| {
        trace!("running gallery set_scroll_top");
        let new_scroll_top = gallery_elm.scroll_top();
        let prev_scroll_top = get_query_scroll.get_untracked().unwrap_or_default();
        if new_scroll_top == prev_scroll_top {
            return;
        }

        let id = gallery_elm.id();
        trace!("scroll top of {} {}", id, new_scroll_top);
        debug_data_push("gallery_scroll_set", new_scroll_top.to_string());
        set_query_scroll.set(if new_scroll_top == 0 {
            None
        } else {
            Some(new_scroll_top)
        });
    };

    gallery_ref.add_resize_observer(move |entry, _observer| {
        trace!("running gallery resize");
        let Some(entry) = entry.first() else {
            return;
        };
        let width = entry.content_rect().width() as u32;

        let gallery = gallery_api.items;
        let prev_imgs = gallery.get_untracked();
        trace!("stage r1: width:{width} {prev_imgs:#?} ");
        let resized_imgs = resize_v2(prev_imgs, width, row_height);
        trace!("stage r2 {resized_imgs:#?}");
        gallery.set(resized_imgs);
    });

    let intersection_top = Intersection::new(move |entries, b| {
        trace!("running gallery intersection top");
        let (Some(entry), Some(gallery_elm)) = (entries.first(), gallery_ref.get_untracked())
        else {
            return;
        };

        let id = entry.target().id();

        trace!("gallery intersection top 0 {id}");
        let is_enabled = top_intersector_switch.is_enabled(entry.is_intersecting());
        if !is_enabled {
            trace!("gallery intersection top 1 {id}");
            return;
        }
        trace!("gallery intersection top 2 {id}");

        let width = gallery_elm.client_width() as u32;
        let height = gallery_elm.client_height() as f64 * 2.0;
        let limit = calc_fit_count(width, height, row_height);
        let time = time_now_micro();
        // let time = get_query_time.get_untracked().unwrap_or_else(|| time_now_ns());
        debug_data_push("gallery_interval_top_triggered", "null");
        set_gallery(width, height, false, limit, time);
    });

    let intersection_down = Intersection::new(move |entries, b| {
        trace!("running gallery intersection btm");
        let (Some(entry), Some(gallery_elm)) = (entries.first(), gallery_ref.get_untracked())
        else {
            return;
        };
        let id = entry.target().id();

        trace!("gallery intersection btm 0 {id}");
        let is_enabled = down_intersector_switch.is_enabled(entry.is_intersecting());
        if !is_enabled {
            trace!("gallery intersection btm 2 {id}");
            return;
        }
        trace!("gallery intersection btm 3 {id}");

        let width = gallery_elm.client_width() as u32;
        let height = gallery_elm.client_height() as f64 * 2.0;
        let limit = calc_fit_count(width, height, row_height);
        let time = time_now_micro();
        // let time = get_query_time.get_untracked().unwrap_or_else(|| time_now_ns());
        debug_data_push("gallery_interval_down_triggered", "null");
        set_gallery(width, height, true, limit, time);
    });

    let _ = interval::new(
        move |_handle| {
            let Some(gallery_elm) = gallery_ref.get_untracked() else {
                trace!("gallery NOT found");
                return;
            };
            if gallery_api.is_empty() {
                return;
            }
            set_scroll_top(&gallery_elm);
        },
        Duration::from_millis(500),
    );

    let get_imgs = move || {
        let imgs = gallery_api.items.get();

        imgs.into_iter()
            .enumerate()
            .map({ move |(i, img)| view! {<GalleryImg img />} })
            .collect_view()
    };

    Effect::new(move || {
        trace!("running gallery init");

        let Some(gallery_elm) = gallery_ref.get() else {
            return;
        };

        let width = gallery_elm.client_width() as u32;
        let height = gallery_elm.client_height() as f64 * 2.0;
        let time = get_query_time
            .get_untracked()
            .unwrap_or_else(|| time_now_micro());
        let is_bottom = get_query_direction
            .get_untracked()
            .map(|v| v == "down")
            .unwrap_or(true);

        gallery_api.reset();
        let limit = (if gallery_api.is_empty() {
            get_query_gallery_count.get_untracked()
        } else {
            None
        })
        .unwrap_or_else(|| calc_fit_count(width, height, row_height));

        debug_data_push("gallery_init_executed", "null");
        set_gallery(width, height, is_bottom, limit, time);
        // set_gallery(is_bottom);
    });

    Effect::new(move || {
        let Some(gallery_elm) = gallery_ref.get() else {
            return;
        };
        trace!("running gallery reset");

        let direction = get_query_direction.get();
        let count = get_query_gallery_count.get();
        let scroll = get_query_scroll.get();

        let new_tags = get_query_tags.get().unwrap_or_default();
        let old_tags_val = old_tags.get_value();
        let tags_are_same = new_tags == old_tags_val;
        if !tags_are_same {
            old_tags.set_value(new_tags);
        }

        if (direction.is_some()
            || count.is_some()
            || scroll.is_some()
            || !gallery_api.is_initialized())
            && tags_are_same
        {
            trace!("running gallery BOUNCED");
            return;
        }

        trace!("running gallery reset SUCCESS");

        gallery_api.reset();
        scroll_correction.reset();
        set_query_scroll.set(None);
        set_query_time(None);
        top_intersector_switch.reset();
        down_intersector_switch.reset();

        let width = gallery_elm.client_width() as u32;
        let height = gallery_elm.client_height() as f64 * 2.0;
        let limit = calc_fit_count(width, height, row_height);
        let time = time_now_micro();

        debug_data_push("gallery_reset_executed", "null");
        set_gallery(width, height, true, limit, time);
    });

    gallery_ref.add_mutation_observer(
        move |entries, observer| {
            debug_data_push("gallery_mutated", "true");
            trace!("IT HAS MUTATED");
            let Some(gallery_elm) = gallery_ref.get_untracked() else {
                trace!("gallery NOT found");
                return;
            };

            if gallery_api.is_empty() {
                return;
            }

            if let Some(scroll) = get_query_scroll.get_untracked()
                && !gallery_initialized.get_value()
            {
                debug_data_push("gallery_scroll_read", scroll.to_string());
                gallery_elm.scroll_by_with_x_and_y(0.0, scroll as f64);
                gallery_initialized.set_value(true);
            } else {
                set_scroll_top(&gallery_elm);
            }

            scroll_correction.run(&gallery_elm);

            top_intersector_switch.reset();
            down_intersector_switch.reset();
            if let Some(first_elm) = gallery_elm.first_element_child() {
                trace!("mutation hooked to first elm");
                intersection_top.observe_only(first_elm);
            } else {
                trace!("mutation NOT hooked to first elm");
            }

            if let Some(last_elm) = gallery_elm.last_element_child() {
                trace!("mutation hooked to last elm");
                intersection_down.observe_only(last_elm);
            } else {
                trace!("mutation NOT hooked to last elm");
            }

            test_id.update(|v| *v += 1);
        },
        MutationObserverOptions::new()
            .subtree()
            // .set_attributes()
            .set_child_list(), // .character_data()
                               // ,
    );

    // let is_loading = move || spawner.is_busy.get();
    let test_id = move || format!("gallery_mut_index_{}", test_id.get());
    let when_loading = move || spawner.is_busy.get();
    let when_empty = move || !when_loading() && gallery_api.items.with(|v| v.is_empty());

    let class_fn = move || format!("relative overflow-hidden {}", class.get());

    view! {
        <div class=class_fn>
            <div
                id="gallery"
                data-testid=test_id
                node_ref=gallery_ref
                class=" z-10 w-full h-full relative overflow-y-scroll overflow-x-hidden"
            >
                {
                    get_imgs
                }
            </div>
            <Show when=when_loading>
                <Loading/>
            </Show>
            <Show when=when_empty>
                <NotFound/>
            </Show>
        </div>
    }
}
// <Show when=is_loading>
//     <p id="gallery_loading_bar">"loading..."</p>
// </Show>
// <Show when=move|| !is_loading()>
//     <div id="gallery-container" class="w-full h-full">
//     </div>
// </Show>

pub fn elm_id_img_thumbnail(id: i64) -> String {
    format!("{}-thumbnail", id)
}

pub fn elm_id_img_link(id: i64) -> String {
    format!("{}-link", id)
}

pub fn elm_id_img_container(id: i64) -> String {
    format!("{}-container", id)
}

// pub fn GalleryImg<FetchBtmFn, FetchTopFn, OnClickFn>(
#[component]
pub fn GalleryImg(#[prop(into)] img: Signal<Img>) -> impl IntoView {
    let spawner = Spawner::new();
    let page = PageState::get();

    let view_left = move || img.with(|img| img.view_pos_x);
    let view_top = move || img.with(|img| img.view_pos_y);
    let view_width = move || img.with(|img| img.view_width);
    let view_height = move || img.with(|img| img.view_height);
    let author_username = move || img.with(|img| img.username.clone());
    let author_pfp_hash = move || img.with(|img| img.pfp_hash);
    let author_pfp_state = move || img.with(|img| img.pfp_state);
    let image_exists = move || img.with(|img| img.image_exists);
    let likes = move || img.with(|img| img.likes);
    let liked_untracked = move || img.with_untracked(|img| img.liked);
    let post_state = move || img.with(|img| img.post_state);
    let user_state = move || img.with(|img| img.user_state);
    let created_at = move || img.with(|img| img.created_at);
    let post_id = move || img.with(|img| img.post_id);
    let post_id_untracked = move || img.with_untracked(|img| img.post_id);
    let hash = move || img.with(|img| img.hash);
    let state = move || img.with(|img| img.state);

    let value_left = move || format!("{}px", view_left());
    let value_top = move || format!("{}px", view_top());
    let value_width = move || format!("{}px", view_width());
    let value_height = move || format!("{}px", view_height());
    let value_date = move || {
        format!(
            "{} ago",
            micro_to_str(time_now_micro().saturating_sub(created_at()))
        )
    };

    let link_post = move || link_relative_post(post_id());
    let link_img = move || link_relative_post_image_bytes_get_by_hash(post_id(), hash());
    let link_author = move || link_relative_profile_gallery(author_username());

    let is_logged_in = move || page.is_logged_in().unwrap_or_default();
    let is_not_my_post = move || author_username() != page.acc_username();
    let is_my_post = move || !is_not_my_post();
    let can_see_hidden = move || page.acc_contains_perm(RoleValue::PermissionSeeHidden);
    let when_show_like_btn = move || is_logged_in() && is_not_my_post();

    let when_show_image =
        move || image_exists() && state().is_active() || (can_see_hidden() || is_my_post());
    let when_hide_image = move || !when_show_image();

    let liked = RwSignal::new(liked_untracked());

    let post_like_state =
        PostLikeState::new_with_data(create_client(), post_id_untracked().into(), liked);
    let class_like = move || {
        format!(
            "size-6 self-center cursor-pointer {}",
            match liked.get() {
                // LikeState::Loading => "text-base00",
                false => "hover:fill-base03",
                true => "fill-base05",
            }
        )
    };

    let container_border_color =
        move || match (user_state().is_inactive(), post_state().is_inactive()) {
            (true, _) => "border-4 border-base08",
            (_, true) => "border-4 border-base0A",
            _ => "",
        };

    let class_container = move || {
        format!(
            "w-full h-full relative group z-[13] {}",
            container_border_color()
        )
    };

    let on_like = move |_| {
        spawner.spawn(async move {
            post_like_state.toggle_like().await;
        })
    };

    let elm_id_img_link = move || elm_id_img_link(post_id());
    let elm_id_thumbnail_link = move || elm_id_img_thumbnail(post_id());
    let elm_id_container = move || elm_id_img_container(post_id());

    view! {
        <div
           class="absolute bg-base00 overflow-hidden"
           style:left=value_left
           style:top=value_top
           style:width=value_width
           style:height=value_height
           id=elm_id_container
        >
            <div class=class_container>
                <a id=elm_id_img_link href=link_post class="opacity-0 flex-col place-content-end absolute left-0 top-0 w-full h-full group-hover:opacity-100 group-hover:bg-linear-to-t from-base01 to-base01/0 z-[11]"></a>
                <div class="opacity-0 group-hover:opacity-100 z-[12] absolute left-0 bottom-0 w-full grid grid-cols-[auto_1fr_auto] gap-2 px-2 pb-2">
                    <Pfp username=author_username state=author_pfp_state hash=author_pfp_hash class="size-10 shrink-0"/>
                    <div class="grid grid-rows-[auto_auto] justify-start ">
                        <div class="grid grid-cols-[1fr_auto]">
                            <a href=link_author class="max-w-full mr-auto text-[1.2rem] text-base0F overflow-hidden text-ellipsis">{author_username}</a>
                            <Show when=when_show_like_btn>
                                <button on:click=on_like >
                                    <SVGPawHollow class=class_like />
                                </button>
                            </Show>
                        </div>
                        <div class="grid grid-cols-[auto_auto_auto] gap-1 whitespace-nowrap place-items-center justify-start">
                            <p class="max-w-full overflow-hidden text-ellipsis text-[1rem]">{value_date}</p>
                            <div class="size-2 rounded-full bg-base05 "></div>
                            <p class="max-w-full overflow-hidden text-ellipsis text-[1rem]">{likes}" paws"</p>
                        </div>
                    </div>
                </div>
                <Show when=when_show_image>
                    <img
                        class="relative z-10"
                        id=elm_id_thumbnail_link
                        style:width=value_width
                        style:height=value_height
                        src=link_img
                    />
                </Show>
                <Show when=when_hide_image>
                    <div
                        class="relative z-10 border-2 border-base05 bg-base02 grid items-center text-center"
                        id=elm_id_thumbnail_link
                        style:width=value_width
                        style:height=value_height
                    >
                    "No Images"
                    </div>
                </Show>
                <div class="w-[calc(100%-1rem)] h-[calc(100%-1rem)] bg-base02 animate-pulse absolute left-0 top-0 m-[0.5rem] " ></div>
            </div>
        </div>
    }
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Img {
    pub post_id: i64,
    pub username: String,
    pub user_state: UserState,
    pub post_state: PostState,
    pub pfp_hash: i64,
    pub pfp_state: FileImageState,
    pub state: FileImageState,
    pub hash: i64,
    pub extension: String,
    pub width: u32,
    pub height: u32,
    pub liked: bool,
    pub likes: u32,
    pub image_exists: bool,
    pub view_width: f64,
    pub view_height: f64,
    pub view_pos_x: f64,
    pub view_pos_y: f64,
    // #[serde(serialize_with = "from_u128_custom")]
    pub created_at: u64,
}

fn from_u128_custom<S: serde::Serializer>(v: &u128, serializer: S) -> Result<S::Ok, S::Error> {
    use serde::Serialize;
    let v = v.to_string();
    v.serialize(serializer)
}

impl From<PostSearchRes> for Img {
    fn from(post: PostSearchRes) -> Self {
        // let files_count = user_post.file.len();
        // let post_thumbnail = user_post.file.first().cloned().unwrap_or(PostFile {
        //     width: 400,
        //     height: 400,
        //     size_bytes: 400 * 400,
        //     proccesed: true,
        //     hash: "404".to_string(),
        //     extension: "webp".to_string(),
        // });
        let image_exists = post.image_hash != 0;
        let (width, height) = if image_exists {
            (post.image_width, post.image_height)
        } else {
            (400, 400)
        };
        Self {
            post_id: post.id,
            username: post.user_username,
            user_state: post.user_state,
            post_state: post.state,
            pfp_hash: post.pfp_hash,
            pfp_state: post.pfp_state,
            state: post.image_state,
            width,
            height,
            liked: post.liked,
            likes: post.likes,
            hash: post.image_hash,
            extension: post.image_extension,
            image_exists,
            view_width: 0.0,
            view_height: 0.0,
            view_pos_x: 0.0,
            view_pos_y: 0.0,
            created_at: post.created_at,
        }
    }
}

impl Display for Img {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "Img::new_full({}, {}, {}, {:.64}, {:.64}, {:.64}, {:.64})",
            // "Img::new_full({}, {}, {}, {:.32}, {:.32}, {:.32}, {:.32})",
            self.post_id,
            self.width,
            self.height,
            self.view_width,
            self.view_height,
            self.view_pos_x,
            self.view_pos_y
        )
    }
}

impl ResizableImage for Img {
    fn get_id(&self) -> i64 {
        self.post_id
    }
    // fn get_post_link(&self) -> String {
    //     link_relative_post(self.post_id)
    //     // link_post(&self.username, &self.key)
    // }
    // fn get_img_link(&self) -> String {
    //     link_relative_post_image_bytes_get_by_hash(self.post_id, self.hash)
    //     // link_img(&self.hash, &self.extension)
    // }
    fn get_width(&self) -> u32 {
        self.width
    }
    fn get_height(&self) -> u32 {
        self.height
    }
    fn set_size(&mut self, view_width: f64, view_height: f64, pos_x: f64, pos_y: f64) {
        self.view_width = view_width;
        self.view_height = view_height;
        self.view_pos_x = pos_x;
        self.view_pos_y = pos_y;
    }

    fn set_pos_x(&mut self, pos_x: f64) {
        self.view_pos_x = pos_x;
    }
    fn set_pos_y(&mut self, pos_y: f64) {
        self.view_pos_y = pos_y;
    }

    fn get_pos_x(&self) -> f64 {
        self.view_pos_x
    }
    fn get_pos_y(&self) -> f64 {
        self.view_pos_y
    }

    fn get_size(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    fn get_view_height(&self) -> f64 {
        self.view_height
    }
}

impl Img {
    pub fn new(width: u32, height: u32) -> Self {
        let id = random_u32();

        Self {
            post_id: id as i64,
            username: "bot".to_string(),
            user_state: UserState::Active,
            post_state: PostState::Active,
            pfp_hash: 0,
            pfp_state: FileImageState::default(),
            state: FileImageState::default(),
            hash: 0,
            extension: "webp".to_string(),
            image_exists: false,
            liked: false,
            likes: 0,
            width,
            height,
            view_width: 0.0,
            view_height: 0.0,
            view_pos_x: 0.0,
            view_pos_y: 0.0,
            created_at: 0,
        }
    }

    pub fn rand(id: i64) -> Self {
        let width = random_u32_ranged(500, 1000);
        let height = random_u32_ranged(500, 1000);

        Self {
            post_id: id,
            username: "bot".to_string(),
            hash: 0,
            user_state: UserState::Active,
            post_state: PostState::Active,
            pfp_hash: 0,
            pfp_state: FileImageState::default(),
            state: FileImageState::default(),
            extension: "webp".to_string(),
            image_exists: true,
            liked: false,
            likes: 0,
            width,
            height,
            view_width: 0.0,
            view_height: 0.0,
            view_pos_x: 0.0,
            view_pos_y: 0.0,
            created_at: 0,
        }
    }

    pub fn rand_vec(n: usize) -> Vec<Self> {
        let mut output = Vec::new();
        for i in 0..n {
            output.push(Img::rand(i as i64));
        }
        output
    }
}

pub trait ResizableImage {
    fn get_id(&self) -> i64;
    // fn get_post_link(&self) -> String;
    // fn get_img_link(&self) -> String;
    fn get_width(&self) -> u32;
    fn get_height(&self) -> u32;
    fn get_size(&self) -> (u32, u32);
    fn get_pos_y(&self) -> f64;
    fn get_pos_x(&self) -> f64;
    fn get_view_height(&self) -> f64;
    fn set_size(&mut self, view_width: f64, view_height: f64, pos_x: f64, pos_y: f64);
    fn set_pos_x(&mut self, pos_x: f64);
    fn set_pos_y(&mut self, pos_y: f64);
    fn scaled_by_height(&self, scaled_height: u32) -> (f64, f64) {
        let (width, height) = self.get_size();
        let ratio = width as f64 / height as f64;
        let scaled_w = width as f64 - (height.saturating_sub(scaled_height) as f64 * ratio);
        (scaled_w, ratio)
    }
}

pub fn resize_v2<IMG>(mut imgs: Vec<IMG>, width: u32, row_height: u32) -> Vec<IMG>
where
    IMG: ResizableImage + Clone + Display + Debug,
{
    let rows = get_rows_to_bottom(&imgs, 0, width, row_height);
    trace!("rows inbetween: {rows:#?}");
    set_rows_to_bottom(&mut imgs, &rows, width);
    imgs
}

pub fn get_total_height<IMG>(imgs: &[IMG]) -> f64
where
    IMG: ResizableImage + Clone + Display + Debug,
{
    imgs.last()
        .map(|img| img.get_pos_y() + img.get_view_height())
        .unwrap_or_default()
}

pub fn add_imgs_to_bottom<IMG>(
    mut imgs: Vec<IMG>,
    new_imgs: Vec<IMG>,
    width: u32,
    heigth: f64,
    row_height: u32,
) -> (Vec<IMG>, f64)
where
    IMG: ResizableImage + Clone + Display + Debug,
{
    trace!(
        "INPUT FOR ADD IMGS TO BOTTOM {} x {} x {}\nold_imgs: {}\nnew_imgs: {}",
        width,
        heigth,
        row_height,
        vec_img_to_string(&imgs),
        vec_img_to_string(&new_imgs)
    );
    if new_imgs.is_empty() {
        return (imgs, 0.0);
    }
    let height_before_remove = get_total_height(&imgs);
    trace!("stage 0(KOKheight_before_remove: {height_before_remove}): {imgs:#?}");
    if let Some(cut_index) = remove_until_fit_from_top(&mut imgs, heigth) {
        imgs = imgs[cut_index..].to_vec();
        trace!("stage 1 ({cut_index}): {imgs:#?}");
    }
    normalize_imgs_y_v2(&mut imgs);
    let height_after_remove = get_total_height(&imgs);
    trace!(
        "stage 2(KOKheight_before_remove: {height_before_remove}, height_after_remove: {height_after_remove}): {imgs:#?}"
    );
    let offset = imgs
        .len()
        .checked_sub(1)
        .map(|offset| get_row_start(&mut imgs, offset))
        .unwrap_or_default();
    imgs.extend(new_imgs);
    trace!("stage 4: {imgs:#?}");
    let rows = get_rows_to_bottom(&imgs, offset, width, row_height);
    set_rows_to_bottom(&mut imgs, &rows, width);
    let height_final = get_total_height(&imgs);
    let scroll_by = height_after_remove - height_before_remove;
    trace!(
        "stage 5(KOKheight_before_remove: {height_before_remove}, height_after_remove: {height_after_remove}, height_final: {height_final}, scroll_by: {scroll_by}): {imgs:#?}"
    );
    trace!(
        "INPUT FOR ADD IMGS TO BOTTOM OUTPUT {}\n{}",
        scroll_by,
        vec_img_to_string(&imgs),
    );

    (imgs, scroll_by)
}

pub fn add_imgs_to_top<IMG>(
    mut old_imgs: Vec<IMG>,
    mut new_imgs: Vec<IMG>,
    width: u32,
    heigth: f64,
    row_height: u32,
) -> (Vec<IMG>, f64)
where
    IMG: ResizableImage + Clone + Display + Debug,
{
    trace!(
        "INPUT FOR ADD IMGS TO TOP {} x {} x {}\nold_imgs: {}\nnew_imgs: {}",
        width,
        heigth,
        row_height,
        vec_img_to_string(&old_imgs),
        vec_img_to_string(&new_imgs)
    );
    if new_imgs.is_empty() {
        return (old_imgs, 0.0);
    }
    let height_before_remove = get_total_height(&old_imgs);
    trace!("stage 0: {old_imgs:#?}");
    if let Some(cut_index) = remove_until_fit_from_bottom(&mut old_imgs, heigth) {
        old_imgs = old_imgs[..cut_index].to_vec();
        trace!("stage 1 ({cut_index}): {old_imgs:#?}");
    }

    let height_after_remove = get_total_height(&old_imgs);

    // 2 because .len() twice adds 2
    let offset = (old_imgs.len() + new_imgs.len()).saturating_sub(2);

    // let Some(offset) = old_imgs
    //     .len()
    //     .checked_add(new_imgs.len())
    //     .and_then(|v| v.checked_sub(2))
    // else {
    //     trace!("returning old imgs {old_imgs:#?}");
    //     return (old_imgs, 0.0);
    // };

    new_imgs.extend(old_imgs);
    old_imgs = new_imgs;

    let offset = get_row_end(&mut old_imgs, offset);
    trace!("stage 4(offset: {offset}): {old_imgs:#?}");
    let rows = get_rows_to_top(&old_imgs, offset, width, row_height);
    set_rows_to_top(&mut old_imgs, &rows, width);
    trace!("stage 2: {old_imgs:#?}");
    normalize_imgs_y_v2(&mut old_imgs);
    let height_final = get_total_height(&old_imgs);
    let scroll_by = height_final - height_after_remove;

    trace!(
        "stage 5(KOKheight_before_remove: {height_before_remove}, height_after_remove: {height_after_remove}, height_final: {height_final}, scroll_by: {scroll_by}): {old_imgs:#?}"
    );
    trace!(
        "INPUT FOR ADD IMGS TO TOP OUTPUT {}\n{}",
        scroll_by,
        vec_img_to_string(&old_imgs),
    );
    (old_imgs, scroll_by)
}

pub fn normalize_imgs_y_v2<IMG>(imgs: &mut [IMG])
where
    IMG: ResizableImage,
{
    if let Some(y) = imgs
        .first()
        .map(|img| img.get_pos_y())
        .and_then(|y| if y == 0.0 { None } else { Some(y) })
    {
        imgs.iter_mut().for_each(|img| {
            img.set_pos_y(img.get_pos_y() - y);
        })
    }
}

pub fn normalize_y<IMG>(imgs: &mut [IMG])
where
    IMG: ResizableImage,
{
    let Some((first_y, first_height)) = imgs.first().map(|v| (v.get_pos_y(), v.get_view_height()))
    else {
        return;
    };
    let needs_normalizing = first_y < 0.0;
    if !needs_normalizing {
        return;
    }

    let mut prev_y: f64 = first_y;
    let mut prev_height: f64 = first_height;
    let mut offset_y: f64 = 0.0;

    for img in imgs {
        let current_y = img.get_pos_y();

        if current_y != prev_y {
            prev_y = current_y;
            offset_y += prev_height;
            prev_height = img.get_view_height();
        }

        img.set_pos_y(offset_y);
    }
}

pub fn remove_until_fit_from_bottom<IMG>(imgs: &[IMG], view_height: f64) -> Option<usize>
where
    IMG: ResizableImage,
{
    imgs.iter()
        .rev()
        .map(|img| img.get_pos_y() + img.get_view_height())
        .position(|current_row_height| current_row_height <= view_height)
        .and_then(|i| if i == 0 { None } else { Some(i) })
        .inspect(|i| trace!("remove i: {i}"))
        .and_then(|i| imgs.len().checked_sub(i))
}

pub fn remove_until_fit_from_top<IMG>(imgs: &[IMG], view_height: f64) -> Option<usize>
where
    IMG: ResizableImage,
{
    imgs.last()
        .map(|v| v.get_pos_y() + v.get_view_height())
        .and_then(|total_height| {
            imgs.iter()
                .map(|img| img.get_pos_y() + img.get_view_height())
                .position(|current_row_height| total_height - current_row_height < view_height)
                .inspect(|i| trace!("remove rev i: {i}"))
                .and_then(|i| if i == 0 { None } else { Some(i) })
        })
}

#[derive(Debug, Default, Clone, Copy, PartialEq, PartialOrd)]
pub struct Row {
    pub aspect_ratio: f64,
    pub total_scaled_width: f64,
    pub total_original_width: u32,
    pub start_at: usize,
    pub end_at: usize,
}

impl Row {
    pub fn new(
        start_at: usize,
        end_at: usize,
        aspect_ratio: f64,
        total_original_width: u32,
        total_scaled_width: f64,
    ) -> Self {
        Self {
            start_at,
            end_at,
            aspect_ratio,
            total_original_width,
            total_scaled_width,
        }
    }
}

pub fn get_rows_to_bottom(
    imgs: &[impl ResizableImage],
    offset: usize,
    max_width: u32,
    row_height: u32,
) -> Vec<Row> {
    imgs.iter()
        .enumerate()
        .skip(offset)
        .inspect(|(i, img)| {
            trace!("i={} img_id={}", i, img.get_id());
        })
        .map(|(i, img)| {
            (
                i,
                img.get_id(),
                img.get_width(),
                img.scaled_by_height(row_height),
            )
        })
        .fold(
            Vec::<Row>::new(),
            |mut rows, (i, id, img_width, (scaled_width, ratio))| {
                if ratio.is_infinite() {
                    error!("invalid image: id: {id}");
                    return rows;
                }
                if let Some(row) = rows.last_mut() {
                    let img_fits_in_row = row.total_scaled_width + scaled_width <= max_width as f64;
                    // if img_fits_in_row && (row.aspect_ratio + ratio) < 5.0 {
                    if img_fits_in_row {
                        row.aspect_ratio += ratio;
                        row.end_at = i;
                        row.total_original_width += img_width;
                        row.total_scaled_width += scaled_width;
                        return rows;
                    }
                }
                rows.push(Row {
                    aspect_ratio: ratio,
                    total_scaled_width: scaled_width,
                    total_original_width: img_width,
                    start_at: i,
                    end_at: i,
                });
                rows
            },
        )
}

pub fn get_rows_to_top(
    imgs: &[impl ResizableImage],
    offset: usize,
    max_width: u32,
    row_height: u32,
) -> Vec<Row> {
    imgs.iter()
        .rev()
        .skip(imgs.len().saturating_sub(offset + 1))
        .enumerate()
        .inspect(|(i, img)| {
            trace!("i={} img_id={}", offset.saturating_sub(*i), img.get_id());
        })
        .map(|(i, img)| {
            (
                offset.saturating_sub(i),
                img.get_id(),
                img.get_width(),
                img.scaled_by_height(row_height),
            )
        })
        .fold(
            Vec::<Row>::new(),
            |mut rows, (i, id, img_width, (scaled_width, ratio))| {
                if ratio.is_infinite() {
                    error!("invalid image: id: {id}");
                    return rows;
                }
                if let Some(row) = rows.last_mut() {
                    let img_fits_in_row = row.total_scaled_width + scaled_width <= max_width as f64;
                    if img_fits_in_row {
                        row.aspect_ratio += ratio;
                        row.start_at = i;
                        row.total_scaled_width += scaled_width;
                        row.total_original_width += img_width;
                        return rows;
                    }
                }
                rows.push(Row {
                    aspect_ratio: ratio,
                    total_scaled_width: scaled_width,
                    total_original_width: img_width,
                    start_at: i,
                    end_at: i,
                });
                rows
            },
        )
}

pub fn set_rows_to_bottom(
    imgs: &mut [impl ResizableImage + Display],
    rows: &[Row],
    max_width: u32,
) {
    let mut row_pos_y = rows
        .first()
        .and_then(|row| row.start_at.checked_sub(1))
        .and_then(|i| imgs.get(i))
        .map(|img| img.get_pos_y() + img.get_view_height())
        .unwrap_or_default();
    trace!(
        "row_pos_y: {}, {:#?} {}",
        row_pos_y,
        rows,
        vec_img_to_string(imgs)
    );
    let len = rows.len();
    let last_row_width_is_small = rows
        .last()
        .map(|v| v.total_scaled_width <= max_width as f64)
        .unwrap_or(false);

    let chunks: &[(&[Row], f64)] = if len > 1 && last_row_width_is_small {
        &[
            (&rows[..len - 1], max_width as f64),
            (
                &rows[len - 1..],
                rows.last().map(|v| v.total_scaled_width).unwrap(),
            ),
        ]
    } else if last_row_width_is_small {
        &[(rows, rows.last().map(|v| v.total_scaled_width).unwrap())]
    } else {
        &[(rows, max_width as f64)]
    };

    trace!("chunks bottom {chunks:#?}");
    chunks.iter().for_each(|(rows, max_width)| {
        rows.iter().for_each(|row| {
            trace!(
                "row_height: f64 = max_width as f64 / row.aspect_ratio = {max_width} / {}",
                row.aspect_ratio
            );
            let row_height: f64 = *max_width / row.aspect_ratio;
            let mut row_pos_x = 0.0;
            imgs[row.start_at..=row.end_at].iter_mut().for_each(|img| {
                let (width, height) = img.get_size();
                let new_width = row_height * (width as f64 / height as f64);
                img.set_size(new_width, row_height, row_pos_x, row_pos_y);
                row_pos_x += new_width;
            });
            trace!("row_pos_y += row_height = {row_pos_y} += {row_height}");
            row_pos_y += row_height;
        });
    });
}

pub fn set_rows_to_top(imgs: &mut [impl ResizableImage], rows: &[Row], max_width: u32) {
    let mut row_pos_y = rows
        .first()
        .and_then(|row| row.end_at.checked_add(1))
        .and_then(|i| imgs.get(i))
        .map(|img| img.get_pos_y())
        .unwrap_or(0.0);
    trace!("row_pos_y: {}, {:#?}", row_pos_y, rows);

    let len = rows.len();
    let last_row_width_is_small = rows
        .last()
        .map(|v| v.total_scaled_width <= max_width as f64)
        .unwrap_or(false);

    let chunks: &[(&[Row], f64)] = if len > 1 && last_row_width_is_small {
        &[
            (&rows[..len - 1], max_width as f64),
            (
                &rows[len - 1..],
                rows.last().map(|v| v.total_scaled_width).unwrap(),
            ),
        ]
    } else if last_row_width_is_small {
        &[(rows, rows.last().map(|v| v.total_scaled_width).unwrap())]
    } else {
        &[(rows, max_width as f64)]
    };
    debug!("DEBUGGGGGGGGGGGGGGGG {chunks:#?}");
    trace!("chunks top {chunks:#?}");

    chunks.iter().for_each(|(rows, max_width)| {
        rows.iter().for_each(|row| {
            let row_height: f64 = max_width / row.aspect_ratio;
            let mut row_pos_x = 0.0;
            row_pos_y -= row_height;
            imgs[row.start_at..=row.end_at].iter_mut().for_each(|img| {
                let (width, height) = img.get_size();
                let new_width = row_height * (width as f64 / height as f64);
                img.set_size(new_width, row_height, row_pos_x, row_pos_y);
                row_pos_x += new_width;
            });
        });
    });
}

pub fn get_row_start_or_end(imgs: &[impl ResizableImage], offset: usize, rev: bool) -> usize {
    if rev {
        get_row_start(imgs, offset)
    } else {
        get_row_end(imgs, offset)
    }
}

pub fn get_row_end(imgs: &[impl ResizableImage], offset: usize) -> usize {
    imgs.iter()
        .skip(offset)
        .position(|img| img.get_pos_y() != imgs[offset].get_pos_y())
        .map(|i| i + offset)
        .unwrap_or_else(|| imgs.len())
        .saturating_sub(1)
}

pub fn get_row_start(imgs: &[impl ResizableImage], offset: usize) -> usize {
    imgs.iter()
        .rev()
        .skip(imgs.len().saturating_sub(offset + 1))
        .position(|img| img.get_pos_y() != imgs[offset].get_pos_y())
        .map(|i| offset.saturating_sub(i) + 1)
        .unwrap_or_default()
}

pub fn calc_fit_count(width: u32, height: f64, row_height: u32) -> usize {
    ((width * height as u32) / (row_height * row_height)) as usize * 2
}

#[cfg(test)]
mod resize_tests {

    // use crate::view::app::components::gallery::{get_total_height, vec_img_to_string};

    use super::{
        Row, add_imgs_to_bottom, add_imgs_to_top, get_row_end, get_row_start, get_rows_to_bottom,
        get_rows_to_top, normalize_imgs_y_v2, remove_until_fit_from_bottom,
        remove_until_fit_from_top, resize_v2, set_rows_to_bottom, set_rows_to_top,
    };
    use catsquad_log::prelude::*;
    use std::fmt::Display;
    // use tracing::trace;

    use super::ResizableImage;

    #[derive(Debug, Clone)]
    struct Img {
        pub id: i64,
        pub width: u32,
        pub height: u32,
        pub view_width: f64,
        pub view_height: f64,
        pub view_pos_x: f64,
        pub view_pos_y: f64,
    }

    impl PartialEq for Img {
        fn eq(&self, other: &Self) -> bool {
            self.id == other.id
                && self.width == other.width
                && self.height == other.height
                && self.view_width == other.view_width
                && self.view_height == other.view_height
                && self.view_pos_x == other.view_pos_x
                && self.view_pos_y == other.view_pos_y
        }
    }

    impl Display for Img {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            write!(
                f,
                "Img::new_full({}, {}, {}, {:.64}, {:.64}, {:.64}, {:.64})",
                // "Img::new_full({}, {}, {}, {:.32}, {:.32}, {:.32}, {:.32})",
                self.id,
                self.width,
                self.height,
                self.view_width,
                self.view_height,
                self.view_pos_x,
                self.view_pos_y
            )
        }
    }

    impl Img {
        pub fn new(id: usize, width: u32, height: u32) -> Self {
            Self {
                id: id as i64,
                width,
                height,
                view_width: 0.0_f64,
                view_height: 0.0_f64,
                view_pos_x: 0.0_f64,
                view_pos_y: 0.0_f64,
            }
        }

        pub fn new_full(
            id: usize,
            width: u32,
            height: u32,
            view_width: f64,
            view_height: f64,
            view_pos_x: f64,
            view_pos_y: f64,
        ) -> Self {
            Self {
                id: id as i64,
                width,
                height,
                view_width: view_width,
                view_height: view_height,
                view_pos_x: view_pos_x,
                view_pos_y: view_pos_y,
            }
        }
    }

    impl ResizableImage for Img {
        fn get_id(&self) -> i64 {
            self.id
        }
        // fn get_post_link(&self) -> String {
        //     "test".to_string()
        // }
        // fn get_img_link(&self) -> String {
        //     "test".to_string()
        // }
        fn get_width(&self) -> u32 {
            self.width
        }
        fn get_height(&self) -> u32 {
            self.height
        }
        fn get_size(&self) -> (u32, u32) {
            (self.width, self.height)
        }
        fn get_pos_x(&self) -> f64 {
            self.view_pos_x
        }
        fn get_pos_y(&self) -> f64 {
            self.view_pos_y
        }
        fn get_view_height(&self) -> f64 {
            self.view_height
        }
        fn set_size(&mut self, view_width: f64, view_height: f64, pos_x: f64, pos_y: f64) {
            self.view_width = view_width;
            self.view_height = view_height;
            self.view_pos_x = pos_x;
            self.view_pos_y = pos_y;
        }
        fn set_pos_x(&mut self, pos_x: f64) {
            self.view_pos_x = pos_x;
        }
        fn set_pos_y(&mut self, pos_y: f64) {
            self.view_pos_y = pos_y;
        }
    }

    #[test]
    fn test_get_rows_forward() {
        init_log();

        let imgs = Vec::from([
            //row 0
            Img::new(0, 1000, 500),
            //row 1
            Img::new(1, 500, 500),
            Img::new(2, 500, 500),
            //row 2
            Img::new(3, 500, 500),
        ]);
        let rows = get_rows_to_bottom(&imgs, 0, 1000, 500);
        let expected_rows = Vec::from([
            Row::new(0, 0, 2.0, 1000, 1000.0),
            Row::new(1, 2, 2.0, 1000, 1000.0),
            Row::new(3, 3, 1.0, 500, 500.0),
        ]);
        assert_eq!(expected_rows, rows);

        let rows = get_rows_to_bottom(&imgs, 1, 1000, 500);
        trace!("{:#?}", rows);
        let expected_rows = Vec::from([
            Row::new(1, 2, 2.0, 1000, 1000.0),
            Row::new(3, 3, 1.0, 500, 500.0),
        ]);
        assert_eq!(expected_rows, rows);
    }

    #[test]
    fn test_get_rows_rev() {
        init_log();

        let imgs = Vec::from([
            //row 0
            Img::new(0, 500, 500),
            //row 1
            Img::new(1, 500, 500),
            Img::new(2, 500, 500),
            //row 2
            Img::new(3, 1000, 500),
        ]);
        let rows = get_rows_to_top(&imgs, 2, 1000, 500);
        let expected_imgs = Vec::from([
            Row::new(1, 2, 2.0, 1000, 1000.0),
            Row::new(0, 0, 1.0, 500, 500.0),
        ]);
        assert_eq!(expected_imgs, rows);

        let rows = get_rows_to_top(&imgs, 0, 1000, 500);
        trace!("{:#?}", rows);
        let expected_imgs = Vec::from([Row::new(0, 0, 1.0, 500, 500.0)]);
        assert_eq!(expected_imgs, rows);
    }

    #[test]
    fn test_resize() {
        init_log();

        let imgs = Vec::<Img>::from([
                //row 0
            ]);
        let resized_imgs = resize_v2(imgs, 1000, 500);
        trace!("{resized_imgs:#?}");
        // TODO test resize
    }

    #[test]
    fn test_set_rows() {
        init_log();

        let rows = Vec::from([
            Row::new(0, 0, 2.0, 1000, 1000.0),
            Row::new(1, 2, 2.0, 1000, 1000.0),
            Row::new(3, 3, 1.0, 500, 500.0),
        ]);

        let mut imgs = Vec::from([
            //row 0
            Img::new(0, 1000, 500),
            //row 1
            Img::new(1, 500, 500),
            Img::new(2, 500, 500),
            //row 2
            Img::new(3, 500, 500),
        ]);

        set_rows_to_bottom(&mut imgs, &rows, 1000);

        let expected_imgs = Vec::from([
            //row 0
            Img::new_full(0, 1000, 500, 1000.0, 500.0, 0.0, 0.0),
            //row 1
            Img::new_full(1, 500, 500, 500.0, 500.0, 0.0, 500.0),
            Img::new_full(2, 500, 500, 500.0, 500.0, 500.0, 500.0),
            //row 2
            Img::new_full(3, 500, 500, 500.0, 500.0, 0.0, 1000.0),
        ]);

        assert_eq!(expected_imgs, imgs);

        let rows = Vec::from([
            Row::new(2, 3, 2.0, 0, 0.0),
            Row::new(4, 4, 2.0, 1000, 1000.0),
        ]);

        let mut imgs = Vec::from([
            //row 0
            Img::new_full(0, 500, 500, 500.0, 500.0, 0.0, 0.0),
            Img::new_full(1, 500, 500, 500.0, 500.0, 500.0, 0.0),
            //row 1
            Img::new(2, 500, 500),
            Img::new(3, 500, 500),
            //row 2
            Img::new(4, 1000, 500),
        ]);

        let expected_imgs = Vec::from([
            //row 0
            Img::new_full(0, 500, 500, 500.0, 500.0, 0.0, 0.0),
            Img::new_full(1, 500, 500, 500.0, 500.0, 500.0, 0.0),
            //row 1
            Img::new_full(2, 500, 500, 500.0, 500.0, 0.0, 500.0),
            Img::new_full(3, 500, 500, 500.0, 500.0, 500.0, 500.0),
            //row 2
            Img::new_full(4, 1000, 500, 1000.0, 500.0, 0.0, 1000.0),
        ]);

        set_rows_to_bottom(&mut imgs, &rows, 1000);
        assert_eq!(expected_imgs, imgs);

        let rows = Vec::from([
            Row::new(0, 1, 2.0, 1000, 1000.0),
            Row::new(2, 2, 2.0, 1000, 1000.0),
        ]);

        let mut imgs = Vec::from([
            //row 0
            Img::new_full(1, 500, 500, 500.0, 500.0, 0.0, 0.0),
            Img::new_full(2, 500, 500, 500.0, 500.0, 500.0, 0.0),
            //row 1
            Img::new(3, 1000, 500),
        ]);

        let expected_imgs = Vec::from([
            //row 0
            Img::new_full(1, 500, 500, 500.0, 500.0, 0.0, 0.0),
            Img::new_full(2, 500, 500, 500.0, 500.0, 500.0, 0.0),
            //row 2
            Img::new_full(3, 1000, 500, 1000.0, 500.0, 0.0, 500.0),
        ]);

        set_rows_to_bottom(&mut imgs, &rows, 1000);
        assert_eq!(expected_imgs, imgs);

        let rows = Vec::from([
            Row::new(1, 2, 2.0, 1000, 1000.0),
            Row::new(0, 0, 2.0, 1000, 1000.0),
        ]);

        let mut imgs = Vec::from([
            //row 0
            Img::new(0, 1000, 500),
            //row 1
            Img::new(0, 500, 500),
            Img::new(1, 500, 500),
            //row 2
            Img::new_full(2, 500, 500, 500.0, 500.0, 0.0, 500.0),
            Img::new_full(3, 500, 500, 500.0, 500.0, 500.0, 500.0),
            //row 3
            Img::new_full(4, 1000, 500, 1000.0, 500.0, 0.0, 1000.0),
        ]);

        let expected_imgs = Vec::from([
            //row 0
            Img::new_full(0, 1000, 500, 1000.0, 500.0, 0.0, -500.0),
            //row 1
            Img::new_full(0, 500, 500, 500.0, 500.0, 0.0, 0.0),
            Img::new_full(1, 500, 500, 500.0, 500.0, 500.0, 0.0),
            //row 2
            Img::new_full(2, 500, 500, 500.0, 500.0, 0.0, 500.0),
            Img::new_full(3, 500, 500, 500.0, 500.0, 500.0, 500.0),
            //row 3
            Img::new_full(4, 1000, 500, 1000.0, 500.0, 0.0, 1000.0),
        ]);

        set_rows_to_top(&mut imgs, &rows, 1000);
        assert_eq!(expected_imgs, imgs);

        let rows = Vec::from([
            Row::new(3, 4, 2.0, 1000, 1000.0),
            Row::new(2, 2, 2.0, 1000, 1000.0),
            Row::new(0, 1, 2.0, 1000, 1000.0),
        ]);

        let mut imgs = Vec::from([
            //row 0
            Img::new(0, 500, 500),
            Img::new(1, 500, 500),
            //row 1
            Img::new(0, 1000, 500),
            //row 2
            Img::new(0, 500, 500),
            Img::new(1, 500, 500),
            //row 3
            Img::new_full(2, 500, 500, 500.0, 500.0, 0.0, 500.0),
            Img::new_full(3, 500, 500, 500.0, 500.0, 500.0, 500.0),
            //row 4
            Img::new_full(4, 1000, 500, 1000.0, 500.0, 0.0, 1000.0),
        ]);

        let expected_imgs = Vec::from([
            //row 0
            Img::new_full(0, 500, 500, 500.0, 500.0, 0.0, -1000.0),
            Img::new_full(1, 500, 500, 500.0, 500.0, 500.0, -1000.0),
            //row 1
            Img::new_full(0, 1000, 500, 1000.0, 500.0, 0.0, -500.0),
            //row 2
            Img::new_full(0, 500, 500, 500.0, 500.0, 0.0, 0.0),
            Img::new_full(1, 500, 500, 500.0, 500.0, 500.0, 0.0),
            //row 3
            Img::new_full(2, 500, 500, 500.0, 500.0, 0.0, 500.0),
            Img::new_full(3, 500, 500, 500.0, 500.0, 500.0, 500.0),
            //row 4
            Img::new_full(4, 1000, 500, 1000.0, 500.0, 0.0, 1000.0),
        ]);

        set_rows_to_top(&mut imgs, &rows, 1000);
        assert_eq!(expected_imgs, imgs);
    }

    #[test]
    fn test_get_row_end() {
        init_log();

        let imgs = Vec::from([
            //row 0
            Img::new_full(0, 1000, 500, 1000.0, 500.0, 0.0, 0.0),
            //row 1
            Img::new_full(1, 500, 500, 500.0, 500.0, 0.0, 500.0),
            Img::new_full(2, 500, 500, 500.0, 500.0, 500.0, 500.0),
            //row 2
            Img::new_full(3, 1000, 500, 1000.0, 500.0, 0.0, 1000.0),
        ]);
        assert_eq!(
            [0, 2, 2, 3, 0],
            [
                get_row_end(&imgs, 0),
                get_row_end(&imgs, 1),
                get_row_end(&imgs, 2),
                get_row_end(&imgs, 3),
                get_row_end(&([] as [Img; 0]), 0),
            ]
        );
    }

    #[test]
    fn test_get_row_start() {
        init_log();

        let imgs = Vec::from([
            //row 0
            Img::new_full(0, 1000, 500, 1000.0, 500.0, 0.0, 0.0),
            //row 1
            Img::new_full(1, 500, 500, 500.0, 500.0, 0.0, 500.0),
            Img::new_full(2, 500, 500, 500.0, 500.0, 500.0, 500.0),
            //row 2
            Img::new_full(3, 1000, 500, 1000.0, 500.0, 0.0, 1000.0),
        ]);
        let a = [0, 1, 1, 3, 0];
        let b = [
            get_row_start(&imgs, 0),
            get_row_start(&imgs, 1),
            get_row_start(&imgs, 2),
            get_row_start(&imgs, 3),
            get_row_start(&([] as [Img; 0]), 0),
        ];
        trace!("{:#?} {:#?}", a, b);
        assert_eq!(a, b);
    }

    #[test]
    fn test_add_imgs() {
        init_log();

        // TODO, ASSET SCROLL_BY
        trace!("=======UPDATING IMGS=======");
        let imgs = Vec::from([]);
        let new_imgs = Vec::from([Img::new(4, 500, 500)]);
        let expected_imgs = Vec::from([
            //row 1
            Img::new_full(4, 500, 500, 500.0, 500.0, 0.0, 0.0),
        ]);
        let (imgs, scroll_by) = add_imgs_to_top(imgs, new_imgs, 1000, 500.0, 500);
        trace!(scroll_by);
        assert_eq!(expected_imgs, imgs);
        trace!("=======UPDATING IMGS=======");
        let imgs = Vec::from([]);
        let new_imgs = Vec::from([
            Img::new(4, 500, 500),
            Img::new(5, 500, 500),
            Img::new(6, 500, 500),
            Img::new(7, 500, 500),
        ]);
        let expected_imgs = Vec::from([
            //row 1
            Img::new_full(4, 500, 500, 500.0, 500.0, 0.0, 0.0),
            Img::new_full(5, 500, 500, 500.0, 500.0, 500.0, 0.0),
            //row 2
            Img::new_full(6, 500, 500, 500.0, 500.0, 0.0, 500.0),
            Img::new_full(7, 500, 500, 500.0, 500.0, 500.0, 500.0),
        ]);
        let (imgs, scroll_by) = add_imgs_to_top(imgs, new_imgs, 1000, 500.0, 500);
        trace!(scroll_by);
        assert_eq!(expected_imgs, imgs);
        trace!("=======UPDATING IMGS=======");
        let imgs = Vec::from([
            Img::new_full(0, 1000, 500, 1000.0, 500.0, 0.0, 0.0),
            Img::new_full(1, 500, 500, 500.0, 500.0, 0.0, 500.0),
            Img::new_full(2, 500, 500, 500.0, 500.0, 500.0, 500.0),
            Img::new_full(3, 1000, 500, 1000.0, 500.0, 0.0, 1000.0),
        ]);
        let new_imgs = Vec::from([
            Img::new(4, 500, 500),
            Img::new(5, 500, 500),
            Img::new(6, 500, 500),
            Img::new(7, 500, 500),
        ]);
        let expected_imgs = Vec::from([
            //row 0
            Img::new_full(3, 1000, 500, 1000.0, 500.0, 0.0, 0.0),
            //row 1
            Img::new_full(4, 500, 500, 500.0, 500.0, 0.0, 500.0),
            Img::new_full(5, 500, 500, 500.0, 500.0, 500.0, 500.0),
            //row 2
            Img::new_full(6, 500, 500, 500.0, 500.0, 0.0, 1000.0),
            Img::new_full(7, 500, 500, 500.0, 500.0, 500.0, 1000.0),
        ]);
        let (imgs, scroll_by) = add_imgs_to_bottom(imgs, new_imgs, 1000, 500.0, 500);
        trace!(scroll_by);
        assert_eq!(expected_imgs, imgs);
        trace!("=======UPDATING IMGS=======");
        let imgs = Vec::from([
            Img::new_full(0, 1000, 500, 1000.0, 500.0, 0.0, 0.0),
            Img::new_full(1, 500, 500, 500.0, 500.0, 0.0, 500.0),
            Img::new_full(2, 500, 500, 500.0, 500.0, 500.0, 500.0),
            Img::new_full(3, 1000, 500, 1000.0, 500.0, 0.0, 1000.0),
        ]);
        let new_imgs = Vec::from([
            Img::new(4, 500, 500),
            Img::new(5, 500, 500),
            Img::new(6, 500, 500),
            Img::new(7, 500, 500),
        ]);
        let expected_imgs = Vec::from([
            //row 0
            Img::new_full(4, 500, 500, 500.0, 500.0, 0.0, 0.0),
            Img::new_full(5, 500, 500, 500.0, 500.0, 500.0, 0.0),
            //row 1
            Img::new_full(6, 500, 500, 500.0, 500.0, 0.0, 500.0),
            Img::new_full(7, 500, 500, 500.0, 500.0, 500.0, 500.0),
            //row 2
            Img::new_full(0, 1000, 500, 1000.0, 500.0, 0.0, 1000.0),
        ]);
        let (imgs, scroll_by) = add_imgs_to_top(imgs, new_imgs, 1000, 500.0, 500);
        trace!(scroll_by);
        assert_eq!(expected_imgs, imgs);
    }

    #[test]
    fn img_remove() {
        init_log();

        trace!("=================");
        let mut imgs = [
            //row 0
            Img::new_full(0, 1000, 500, 1000.0, 500.0, 0.0, 0.0),
            //row 1
            Img::new_full(1, 500, 500, 500.0, 500.0, 0.0, 500.0),
            Img::new_full(2, 500, 500, 500.0, 500.0, 500.0, 500.0),
            //row 2
            Img::new_full(3, 1000, 500, 1000.0, 500.0, 0.0, 1000.0),
        ];

        let cut_index = remove_until_fit_from_bottom(&mut imgs, 500.0);
        assert_eq!(Some(1), cut_index);

        trace!("=================");
        let mut imgs = [
            //row 0
            Img::new_full(0, 1000, 500, 1000.0, 500.0, 0.0, 0.0),
            //row 1
            Img::new_full(1, 500, 500, 500.0, 500.0, 0.0, 500.0),
            Img::new_full(2, 500, 500, 500.0, 500.0, 500.0, 500.0),
        ];

        let cut_index = remove_until_fit_from_bottom(&mut imgs, 500.0);
        assert_eq!(Some(1), cut_index);

        trace!("=================");
        let mut imgs = [
            //row 0
            Img::new_full(0, 1000, 500, 1000.0, 500.0, 0.0, 0.0),
            //row 1
            Img::new_full(1, 500, 500, 500.0, 500.0, 0.0, 500.0),
            Img::new_full(2, 500, 500, 500.0, 500.0, 500.0, 500.0),
        ];

        let cut_index = remove_until_fit_from_bottom(&mut imgs, 1000.0);
        assert_eq!(None, cut_index);

        trace!("=================");
        let mut imgs = [
            //row 0
            Img::new_full(0, 1000, 500, 1000.0, 500.0, 0.0, 0.0),
        ];

        let cut_index = remove_until_fit_from_bottom(&mut imgs, 1000.0);
        assert_eq!(None, cut_index);

        trace!("=================");
        let mut imgs = [
            //row 0
            Img::new_full(0, 1000, 500, 1000.0, 500.0, 0.0, 0.0),
            //row 1
            Img::new_full(1, 500, 500, 500.0, 500.0, 0.0, 500.0),
            Img::new_full(2, 500, 500, 500.0, 500.0, 500.0, 500.0),
        ];

        let cut_index = remove_until_fit_from_bottom(&mut imgs, 1000.0);
        assert_eq!(None, cut_index);

        trace!("=================");
        let mut imgs = [
            //row 0
            Img::new_full(0, 1000, 500, 1000.0, 500.0, 0.0, 0.0),
            //row 1
            Img::new_full(1, 500, 500, 500.0, 500.0, 0.0, 500.0),
            Img::new_full(2, 500, 500, 500.0, 500.0, 500.0, 500.0),
            //row 2
            Img::new_full(3, 1000, 500, 1000.0, 500.0, 0.0, 1000.0),
        ];

        let cut_index = remove_until_fit_from_top(&mut imgs, 500.0);
        assert_eq!(Some(3), cut_index);

        trace!("=================");
        let mut imgs = [
            //row 0
            Img::new_full(0, 1000, 500, 1000.0, 500.0, 0.0, 0.0),
            //row 1
            Img::new_full(1, 500, 500, 500.0, 500.0, 0.0, 500.0),
            Img::new_full(2, 500, 500, 500.0, 500.0, 500.0, 500.0),
        ];

        let cut_index = remove_until_fit_from_top(&mut imgs, 500.0);
        assert_eq!(Some(1), cut_index);

        trace!("=================");
        let mut imgs = [
            //row 0
            Img::new_full(0, 1000, 500, 1000.0, 500.0, 0.0, 0.0),
            //row 1
            Img::new_full(1, 500, 500, 500.0, 500.0, 0.0, 500.0),
            Img::new_full(2, 500, 500, 500.0, 500.0, 500.0, 500.0),
        ];

        let cut_index = remove_until_fit_from_top(&mut imgs, 1000.0);
        assert_eq!(None, cut_index);
    }

    #[test]
    fn test_normalize_negative() {
        init_log();

        trace!("=================");
        let mut imgs = Vec::from([
            //row 0
            Img::new_full(0, 500, 500, 500.0, 500.0, 0.0, -1000.0),
            Img::new_full(1, 500, 500, 500.0, 500.0, 500.0, -1000.0),
            //row 1
            Img::new_full(2, 1000, 500, 1000.0, 500.0, 0.0, -500.0),
            //row 2
            Img::new_full(3, 500, 500, 500.0, 500.0, 0.0, 0.0),
            Img::new_full(4, 500, 500, 500.0, 500.0, 500.0, 0.0),
            //row 3
            Img::new_full(5, 500, 500, 500.0, 500.0, 0.0, 500.0),
            Img::new_full(6, 500, 500, 500.0, 500.0, 500.0, 500.0),
            //row 4
            Img::new_full(7, 1000, 500, 1000.0, 500.0, 0.0, 1000.0),
        ]);
        let expected_imgs = Vec::from([
            //row 0
            Img::new_full(0, 500, 500, 500.0, 500.0, 0.0, 0.0),
            Img::new_full(1, 500, 500, 500.0, 500.0, 500.0, 0.0),
            //row 1
            Img::new_full(2, 1000, 500, 1000.0, 500.0, 0.0, 500.0),
            //row 2
            Img::new_full(3, 500, 500, 500.0, 500.0, 0.0, 1000.0),
            Img::new_full(4, 500, 500, 500.0, 500.0, 500.0, 1000.0),
            //row 3
            Img::new_full(5, 500, 500, 500.0, 500.0, 0.0, 1500.0),
            Img::new_full(6, 500, 500, 500.0, 500.0, 500.0, 1500.0),
            //row 4
            Img::new_full(7, 1000, 500, 1000.0, 500.0, 0.0, 2000.0),
        ]);

        normalize_imgs_y_v2(&mut imgs);
        trace!("img {:#?}", imgs);
        assert_eq!(imgs, expected_imgs);

        let mut imgs = Vec::from([
            //row 2
            Img::new_full(3, 500, 500, 500.0, 500.0, 0.0, 1000.0),
            Img::new_full(4, 500, 500, 500.0, 500.0, 500.0, 1000.0),
            //row 3
            Img::new_full(5, 500, 500, 500.0, 500.0, 0.0, 1500.0),
            Img::new_full(6, 500, 500, 500.0, 500.0, 500.0, 1500.0),
            //row 4
            Img::new_full(7, 1000, 500, 1000.0, 500.0, 0.0, 2000.0),
        ]);
        let expected_imgs = Vec::from([
            //row 2
            Img::new_full(3, 500, 500, 500.0, 500.0, 0.0, 0.0),
            Img::new_full(4, 500, 500, 500.0, 500.0, 500.0, 0.0),
            //row 3
            Img::new_full(5, 500, 500, 500.0, 500.0, 0.0, 500.0),
            Img::new_full(6, 500, 500, 500.0, 500.0, 500.0, 500.0),
            //row 4
            Img::new_full(7, 1000, 500, 1000.0, 500.0, 0.0, 1000.0),
        ]);

        normalize_imgs_y_v2(&mut imgs);
        trace!("img {:#?}", imgs);
        assert_eq!(imgs, expected_imgs);
    }
}
