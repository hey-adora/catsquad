use super::ImagesState;
use crate::{Btn, Errs, hook::Spawner};
use catsquad_client::XMLSender;
use catsquad_log::prelude::*;
use catsquad_shared::{
    FILE_IMAGE_STATE_ALL, FileImageSearchRes, FileImageState, Order, i64_to_str,
    link_relative_file_thumbnail_bytes_get_by_hash,
};
use leptos::prelude::*;
use wasm_bindgen::JsCast;
use web_sys::{HtmlInputElement, HtmlSelectElement};

#[component]
pub fn ImagesTable(spawner: Spawner, images_state: ImagesState<XMLSender>) -> impl IntoView {
    // let rows
    // <Errs error=roles_state.err_general/>
    // node_ref=input_role_name
    // on:change=on_check_all_fn
    // checked=roles_state.check_all
    let input_image_state = NodeRef::new();
    let param_search_query = NodeRef::new();
    let param_search_ord = NodeRef::new();
    let param_search_state = NodeRef::new();
    let param_search_limit = NodeRef::new();

    // pagination stuff
    let on_prev_page = move |_| {
        spawner.spawn(async move {
            images_state.prev_page();
            images_state.get_rows().await;
        })
    };

    let on_next_page = move |_| {
        spawner.spawn(async move {
            images_state.next_page();
            images_state.get_rows().await;
        })
    };

    let is_first_page = move || images_state.is_first_page();
    let is_last_page = move || images_state.is_last_page();

    let view_pages_text = move || {
        format!(
            "{}/{}",
            images_state.current_page(),
            images_state.max_page()
        )
    };

    // settings param

    let param_search_state_fn = move |_| {
        let Some(state_elm): Option<HtmlSelectElement> = param_search_state.get_untracked() else {
            return;
        };
        let state = state_elm.value();
        let Ok(state) = FileImageState::try_from(state.as_str()) else {
            images_state.param_state.set(None);
            return;
        };
        images_state.param_state.set(Some(state));
    };

    let param_search_limit_fn = move |_e: web_sys::Event| {
        let Some(input_limit) = param_search_limit
            .get_untracked()
            .and_then(|v: HtmlSelectElement| usize::from_str_radix(v.value().as_str(), 10).ok())
        else {
            return;
        };
        images_state.param_limit.set(input_limit);
    };

    let param_search_ord_fn = move |_e: web_sys::Event| {
        let Some(input_order) = param_search_ord
            .get_untracked()
            .and_then(|v: HtmlSelectElement| Order::try_from(v.value().as_str()).ok())
        else {
            return;
        };
        images_state.param_order.set(input_order);
    };

    //

    let change_image_state_fn = move |_| {
        let Some(state_elm): Option<HtmlSelectElement> = input_image_state.get_untracked() else {
            return;
        };
        let state = state_elm.value();
        let Ok(state) = FileImageState::try_from(state.as_str()) else {
            return;
        };
        spawner.spawn(async move {
            images_state.update_selected_state(state).await;
            state_elm.set_selected_index(0);
        });
    };

    let on_delete_fn = move |_| {
        spawner.spawn(async move {
            images_state.remove_selected().await;
        })
    };

    let on_search_fn = move |_| {
        if let Some(input_query) = param_search_query
            .get_untracked()
            .map(|v: HtmlInputElement| v.value())
        {
            images_state.param_search.set(input_query);
        };

        spawner.spawn(async move {
            images_state.get_pagination().await;
            images_state.get_rows().await;
        })
    };

    let when_is_loading = move || spawner.is_busy.get();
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

    let states = move || {
        FILE_IMAGE_STATE_ALL
            .into_iter()
            .map(|state| {
                let state_str = state.as_str();
                view! {
                    <option value=state_str>{state_str}</option>
                }
            })
            .collect_view()
    };

    let count = move || images_state.page_total_rows.get();

    view! {
        <div class="flex flex-col gap-2 ">
            <h2 class="font-bold text-[1.1rem] text-base06">"Images * "{count}</h2>

            <Errs error=images_state.err_general  />

            <div class="flex flex-wrap gap-2">
                <input
                    autocomplete="off"
                    id="input_image_name"
                    name="input_image_name"
                    placeholder="hash,username or ip"
                    class="bg-base02 rounded-md px-2 h-[2rem] "
                    node_ref=param_search_query
                    />

                <select node_ref=param_search_state on:change=param_search_state_fn class="bg-base02 rounded-md px-2 h-[2rem]" name="param_image_state" id="param_image_state">
                    <option >"any state"</option>
                    {states}
                </select>

                <select node_ref=param_search_ord on:change=param_search_ord_fn class="bg-base02 rounded-md px-2 h-[2rem]" name="input_search_order" id="input_search_order">
                    <option value="desc">desc</option>
                    <option value="asc">asc</option>
                </select>

                <select node_ref=param_search_limit on:change=param_search_limit_fn class="bg-base02 rounded-md px-2 h-[2rem]" name="input_search_limit" id="input_search_limit">
                    <option value="100">100</option>
                    <option value="250">250</option>
                    <option value="500">500</option>
                    <option value="1000">1000</option>
                    <option value="10000">10000</option>
                </select>

                <Btn
                    primary=true
                    on_click=on_search_fn
                    >
                    "Search"
                </Btn>
            </div>


            <div class="flex flex-wrap justify-between gap-2 mt-2">
                <div class="flex flex-wrap justify-start gap-2">
                    <Btn
                        primary=true
                        modal_enable=true
                        modal_title="delete image"
                        modal_text="delete image?"
                        on_click=on_delete_fn
                        >
                        "delete"
                    </Btn>

                    <select node_ref=input_image_state on:change=change_image_state_fn class="bg-base02 rounded-md px-2 h-[2rem]" name="input_image_state" id="input_image_state">
                        <option >"change state"</option>
                        {states}
                    </select>
                </div>

                <div class="flex gap-2 justify-end items-center">
                    <Btn secondary=true disabled=is_first_page on_click=on_prev_page >"-"</Btn>
                    <span class="text-[1.1rem]">
                        {view_pages_text}
                    </span>
                    <Btn secondary=true disabled=is_last_page on_click=on_next_page >"+"</Btn>
                </div>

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
                                <th>"usernames"</th>
                                <th>"user ips"</th>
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
    #[prop(into)] image: Signal<FileImageSearchRes>,
    images_state: ImagesState<XMLSender>,
) -> impl IntoView {
    let user_ips = move || {
        image.with(|v| {
            let mut output = String::new();
            let mut iter = v.ips.clone().into_iter();
            if let Some(ip) = iter.next() {
                output += &ip.to_string();
            }
            for ip in iter {
                output += ",";
                output += &ip.to_string(); // TODO optimize this crap, why strings everywhere
            }
            output
        })
    };

    let usernames = move || {
        image.with(|v| {
            let mut output = String::new();
            let mut iter = v.usernames.clone().into_iter();
            if let Some(username) = iter.next() {
                output += &username.to_string();
            }
            for username in iter {
                output += ",";
                output += &username.to_string(); // TODO optimize this crap, why strings everywhere
            }
            output
        })
    };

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

    //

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
        <td>
            <textarea class="whitespace-nowrap" rows=1 cols=20>
                {usernames}
            </textarea>
        </td>
        <td>
            <textarea class="whitespace-nowrap" rows=1 cols=20>
                {user_ips}
            </textarea>
        </td>

      </tr>
    }
}
