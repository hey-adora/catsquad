use super::ImagesState;
use crate::{Btn, Errs, hook::Spawner};
use catsquad_client::XMLSender;
use catsquad_log::prelude::*;
use catsquad_shared::{
    FileImageSearch, FileImageState, i64_to_str, link_relative_file_thumbnail_bytes_get_by_hash,
};
use leptos::prelude::*;
use wasm_bindgen::JsCast;
use web_sys::HtmlInputElement;

#[component]
pub fn ImagesTable(spawner: Spawner, images_state: ImagesState<XMLSender>) -> impl IntoView {
    // let rows
    // <Errs error=roles_state.err_general/>
    // node_ref=input_role_name
    // on:change=on_check_all_fn
    // checked=roles_state.check_all
    let when_is_loading = move || false;
    let when_is_not_loading = move || !when_is_loading();

    Effect::new(move || {
        spawner.spawn(async move {
            images_state.init().await;
        });
    });

    let rows = move || {
        images_state
            .images
            .get()
            .into_iter()
            .map(|img| view! {<ImageRow image=img images_state />})
            .collect_view()
    };

    let on_check_all_fn = move |_| {
        images_state.check_all.update(|v| *v = !*v);
    };

    let on_activate_fn = move |_| {
        spawner.spawn(async move {
            images_state
                .update_selected_state(FileImageState::Active)
                .await;
        })
    };

    view! {
        <div class="flex flex-col gap-2 ">
            <h2 class="font-bold text-[1.1rem] text-base06">"Images * "{0}</h2>

            <div class="flex gap-2">
                <input
                    autocomplete="off"
                    id="input_image_name"
                    name="input_image_name"
                    placeholder="image name"
                    class="bg-base02 rounded-md px-2 h-[2rem] "
                    />

                <Btn primary=true >
                    "Search"
                </Btn>
            </div>


            <div class="flex justify-start">
                <Btn
                    primary=true
                    modal_enable=true
                    modal_title="delete image"
                    modal_text="delete image?"
                    >
                    "delete"
                </Btn>

                <Btn
                    primary=true
                    modal_enable=true
                    modal_title="activate_image"
                    modal_text="activate image?"
                    on_click=on_activate_fn
                    >
                    "activate"
                </Btn>

            </div>

            <Show when=when_is_loading>
                "loading..."
            </Show>

            <Show when=when_is_not_loading>
                <div class="grid grid-rows-[auto_auto] grid-cols-[1fr]">
                    <div class="mt-2 overflow-x-scroll max-w-full">
                        <table class="table-bordered border-collapse border-spacing-[10rem] border">
                          <thead>
                              <tr>
                                <th>
                                    <input type="checkbox" id="roles_table_checkbox" name="roles_table_checkbox" on:change=on_check_all_fn checked=images_state.check_all />
                                </th>
                                <th>"thumbnail"</th>
                                <th>"state"</th>
                                <th>"hash"</th>
                              </tr>
                          </thead>
                          <tbody>
                              {rows}
                          </tbody>
                        </table>
                    </div>
                </div>
            </Show>
        </div>
    }
}

#[component]
fn ImageRow(
    #[prop(into)] image: Signal<FileImageSearch>,
    images_state: ImagesState<XMLSender>,
) -> impl IntoView {
    let state = move || image.with(|v| v.state.as_str());
    let hash = move || image.with(|v| v.hash);
    let hash_untracked = move || image.with_untracked(|v| v.hash);
    let hash_str = move || i64_to_str(hash());

    let thumbnail_link = move || link_relative_file_thumbnail_bytes_get_by_hash(hash());

    //

    let id = move || format!("{}_checkbox", hash_str());

    let row_is_checked_tracked = move || {
        let hash = hash();
        images_state
            .checked_images
            .with(|v| v.iter().any(|v| *v == hash))
    };
    let is_checked = move || row_is_checked_tracked() || images_state.check_all.get();

    let on_check_fn = move |_event| {
        let hash = hash_untracked();

        let is_checked = images_state
            .checked_images
            .with_untracked(|v| v.iter().any(|v| *v == hash));

        trace!("on_check_fn {hash} {is_checked}");

        if !is_checked {
            images_state.add_checked(hash);
        } else {
            images_state.remove_checked(hash);
        }
    };

    let row_class = move || {
        if is_checked() {
            Some(format!("bg-base06/20"))
        } else {
            None
        }
    };

    Effect::new(move || {
        let state = is_checked();
        let id = id();

        let Some(elm) = document().get_element_by_id(&id) else {
            return;
        };
        let elm: HtmlInputElement = elm.unchecked_into();

        trace!("checked {state}");

        elm.set_checked(state);
    });

    // let title = image.
    // <input on:change=on_check_fn type="checkbox" id=id.clone() name=id />

    view! {
      <tr class=row_class>
        <td >
            <input type="checkbox" on:change=on_check_fn id=id name=id />
        </td>
        <td ><img class="max-h-[5rem]" src=thumbnail_link/></td>
        <td>{state}</td>
        <td>{hash}</td>
      </tr>
    }
}
