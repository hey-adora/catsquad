use crate::{
    PageState,
    hook::{PostImageId, WebFileImageState},
    page::post::post_api::PostApi,
};
use catsquad_shared::{RoleValue, link_relative_post_image_bytes_get_by_hash};
use leptos::prelude::*;
use leptos_router::hooks::use_location;

#[component]
pub fn PostSelectedImg(#[prop(into)] post_id: Signal<i64>, post_api: PostApi) -> impl IntoView {
    let page = PageState::get();
    let location = use_location();

    let selected_img = move || -> AnyView {
        let can_see_hidden = page.acc_contains_perm(RoleValue::PermissionSeeHidden);

        let post_id = post_id.get();
        let hash = location.hash.get();
        let img_id = PostImageId::from(hash);
        let hash = img_id.0;
        let img_id_str = img_id.to_id();

        let selected_file = post_api.imgs.with(|imgs| {
            if hash == 0 {
                return imgs.get(0).cloned();
            }
            imgs.iter()
                .find(|v| v.with_untracked(|v| v.hash == img_id.0))
                .cloned()
        });

        let show_selected_file = selected_file.and_then(|v| {
            v.with(|v| {
                let state = v.state;
                let can_see = state == WebFileImageState::Active
                    || (can_see_hidden && state == WebFileImageState::Error);

                if can_see { Some(v.clone()) } else { None }
            })
        });

        let Some(image) = show_selected_file else {
            return view! {
                <p>
                    "No Image"
                </p>
            }
            .into_any();
        };

        let hash = image.hash;
        let url = link_relative_post_image_bytes_get_by_hash(post_id, hash);

        view! {
            <img id=img_id_str class="max-h-full" src=url />
        }
        .into_any()
    };

    view! {
        <div class="lg:hidden h-[50vh] flex justify-center place-items-center bg-base02" >
            { selected_img }
        </div>
    }
}
