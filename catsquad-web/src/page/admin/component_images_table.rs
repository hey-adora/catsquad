use super::ImagesState;
use crate::{Btn, Errs, hook::Spawner};
use catsquad_client::XMLSender;
use catsquad_shared::{FileImageSearch, link_relative_file_thumbnail_bytes_get_by_hash};
use leptos::prelude::*;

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
            .map(|img| view! {<ImageRow image=img/>})
            .collect_view()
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
                                    <input type="checkbox" id="roles_table_checkbox" name="roles_table_checkbox"  />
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
fn ImageRow(#[prop(into)] image: Signal<FileImageSearch>) -> impl IntoView {
    let state = move || image.with(|v| v.state.as_str());
    let hash = move || image.with(|v| v.hash);

    let thumbnail_link = move || link_relative_file_thumbnail_bytes_get_by_hash(hash());
    // let title = image.

    view! {
      <tr >
        <td>
            <input type="checkbox" />
        </td>
        <td ><img class="max-h-[5rem]" src=thumbnail_link/></td>
        <td>{state}</td>
        <td>{hash}</td>
      </tr>
    }
}
