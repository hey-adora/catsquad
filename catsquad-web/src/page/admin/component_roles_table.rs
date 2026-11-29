use super::roles_state::Role;
use crate::{Btn, SVGTrash, hook::Spawner, page::admin::roles_state::RolesState};
use catsquad_client::XMLSender;
use catsquad_shared::{ROLES_ALL, RoleValue};
use leptos::prelude::*;
use web_sys::HtmlInputElement;

#[component]
pub fn RolesTable(spawner: Spawner, roles_state: RolesState<XMLSender>) -> impl IntoView {
    let input_role_name = NodeRef::new();

    Effect::new(move || {
        spawner.spawn(async move {
            roles_state.init().await;
        });
    });

    let when_is_loading = move || spawner.is_busy.get();
    let when_is_not_loading = move || !when_is_loading();

    // let on_check_all_fn = move |_| {
    //     // user_state.check_all.update(|v| *v = !*v);
    // };

    let on_role_add = move |_| {
        let Some(input_role_name_elm): Option<HtmlInputElement> = input_role_name.get_untracked()
        else {
            return;
        };
        let role_name = input_role_name_elm.value();
        input_role_name_elm.set_value("");

        spawner.spawn(async move {
            roles_state.add_role(role_name, vec![]).await;
        });
    };

    let rows = move || {
        roles_state
            .roles
            .get()
            .into_iter()
            .map(|role| view! {<RoleRow spawner roles_state role/>})
            .collect_view()
    };
    // on:keydown=input_search_fn
    // node_ref=input_search_query

    view! {
        <div class="flex flex-col gap-2 ">
            <h2 class="font-bold text-[1.1rem] text-base06">"Roles * "{0}</h2>

            <div class="flex gap-2">
                <input
                    autocomplete="off"
                    id="input_role_name"
                    name="input_role_name"
                    placeholder="role name"
                    node_ref=input_role_name
                    class="bg-base02 rounded-md px-2 h-[2rem] "
                    />

                <Btn primary=true on_click=on_role_add>
                    "Add"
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
                                    // <input on:change=on_check_all_fn type="checkbox" id="user_table_checkbox" name="user_table_checkbox" checked=user_state.check_all />
                                </th>
                                <th>"name"</th>
                                <th>"permissions"</th>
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
fn RoleRow(
    spawner: Spawner,
    roles_state: RolesState<XMLSender>,
    #[prop(into)] role: Signal<Role>,
) -> impl IntoView {
    let role_name = move || role.with(|v| v.name.clone());
    let role_selector_id = move || format!("{}_selector", role_name());

    let available_role_values = move || {
        let mut role_values = ROLES_ALL.to_vec();
        let used_role_values = role.with(|v| v.values.clone());

        for used_role_value in used_role_values {
            if let Some(pos) = role_values.iter().position(|v| *v == used_role_value) {
                role_values.swap_remove(pos);
            }
        }

        role_values.sort();
        role_values
    };

    let role_value_labels = move || {
        let mut labels = role
            .with(|v| v.values.clone())
            .into_iter()
            .map(|role_value| view! { <RoleValueLabel spawner roles_state role_value />}.into_any())
            .collect_view();

        let available_role_values = available_role_values();
        if !available_role_values.is_empty() {
            let role_values = available_role_values
                .into_iter()
                .map(|v| {
                    let role_value = v.as_str();
                    view! {
                        <option value=role_value >{role_value}</option>
                    }
                })
                .collect_view();
            labels.push(
                view! {
                    <select name=role_selector_id id=role_selector_id>
                        <option >"+"</option>
                        {role_values}
                    </select>
                }
                .into_any(),
            );
        }

        labels
    };

    view! {
      <tr >
        <td>
            <input type="checkbox"/>
        </td>
        <td>{role_name}</td>
        <td class=" flex flex-col items-start gap-2 px-2 py-1">{role_value_labels}</td>
      </tr>
    }
}

#[component]
fn RoleValueLabel(
    spawner: Spawner,
    roles_state: RolesState<XMLSender>,
    #[prop(into)] role_value: Signal<RoleValue>,
) -> impl IntoView {
    let role_value = move || role_value.get().as_str();

    view! {
        <p class="flex items-center gap-2 bg-base02 text-base05 font-bold rounded-md px-2 py-1" >
            {role_value}
            <Btn class="">
                <SVGTrash class="size-[1.1rem] text-base08 "/>
            </Btn>
        </p>
    }
}
