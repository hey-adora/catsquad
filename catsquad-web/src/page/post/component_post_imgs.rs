use crate::{
    PageState,
    hook::{PostImageId, WebFileImageState},
    page::post::post_api::PostApi,
};
use catsquad_shared::{RoleValue, link_relative_post_image_bytes_get_by_hash};
use leptos::prelude::*;

#[component]
pub fn PostImgs(#[prop(optional, into)] post_id: Signal<i64>, post_api: PostApi) -> impl IntoView {
    let page = PageState::get();

    let imgs = move || -> Vec<AnyView> {
        let can_see_hidden = page.acc_contains_perm(RoleValue::PermissionSeeHidden);
        let post_id = post_id.get();
        let imgs = post_api.imgs_links(post_id);

        if imgs.is_empty() {
            let view = view! { <PostImgEmpty/> }.into_any();
            return vec![view];
        }

        post_api
            .imgs
            .get()
            .into_iter()
            .map(|img| {
                let (ratio, hash, state) = img.with(|v| (v.ratio, v.hash, v.state));
                let can_see = state == WebFileImageState::Active
                    || (can_see_hidden && state == WebFileImageState::Error);
                if can_see {
                    let url = link_relative_post_image_bytes_get_by_hash(post_id, hash);
                    view! { <PostImg url ratio hash/> }.into_any()
                } else {
                    view! { <PostImgEmpty/> }.into_any()
                }
            })
            .collect()
    };

    view! {

        <div class="hidden lg:flex flex-col gap-2 lg:overflow-y-scroll" >
            { imgs }
        </div>
    }
}

#[component]
fn PostImgEmpty() -> impl IntoView {
    view! {
        <div style:aspect-ratio="1.0" class=" w-full h-[50%] grid place-items-center bg-base02">
            <p id="id0" >"No Image"</p>
        </div>
    }
}

#[component]
fn PostImg(
    #[prop(into)] hash: Signal<i64>,
    #[prop(into)] ratio: Signal<f64>,
    #[prop(into)] url: Signal<String>,
) -> impl IntoView {
    let id = move || PostImageId::new(hash.get()).to_id();
    let ratio_str = move || ratio.get().to_string();
    view! {
        <div style:aspect-ratio=ratio_str class="w-full grid place-items-center bg-base02">
            <img id=id class="" src=url />
        </div>
    }
}
