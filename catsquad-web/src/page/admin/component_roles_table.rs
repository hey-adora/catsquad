use super::roles_state::Role;
use crate::{Btn, Errs, SVGTrash, hook::Spawner, page::admin::roles_state::RolesState};
use catsquad_client::XMLSender;
use catsquad_log::prelude::*;
use catsquad_shared::{ROLES_ALL, RoleValue};
use leptos::prelude::*;
use wasm_bindgen::JsCast;
use web_sys::{HtmlInputElement, HtmlSelectElement};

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

    let on_check_all_fn = move |_| {
        roles_state.check_all.update(|v| *v = !*v);
    };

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

    let on_roles_remove = move |_| {
        spawner.spawn(async move {
            roles_state.remove_roles_checked().await;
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

    let delete_roles_modal_text = move || {
        let roles = roles_state.roles.get();
        let roles = roles_state
            .get_checked_roles_untrcked()
            .into_iter()
            .map(|role_id| {
                roles
                    .iter()
                    .find(|role| role.id == role_id)
                    .map(|role| role.name.clone())
                    .unwrap_or_else(|| format!("<missing {role_id}>"))
            })
            .collect::<Vec<String>>()
            .join(",");

        format!("delete \"{roles}\" roles?")
    };

    let roles_count = move || roles_state.roles.with(|v| v.len());
    // on:keydown=input_search_fn
    // node_ref=input_search_query

    view! {
        <div class="flex flex-col gap-2 ">
            <h2 class="font-bold text-[1.1rem] text-base06">"Roles * "{roles_count}</h2>

            <Errs error=roles_state.err_general/>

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

            <div class="flex justify-start">
                <Btn
                    primary=true
                    on_click=on_roles_remove
                    modal_enable=true
                    modal_title="delete role"
                    modal_text=delete_roles_modal_text
                    >
                    "delete"
                </Btn>
            </div>

            <Show when=when_is_not_loading>
                <div class="grid grid-rows-[auto_auto] grid-cols-[1fr]">
                    <div class="mt-2 overflow-x-scroll max-w-full">
                        <table class="table-bordered border-collapse border-spacing-[10rem] border">
                          <thead>
                              <tr>
                                <th>
                                    <input on:change=on_check_all_fn type="checkbox" id="roles_table_checkbox" name="roles_table_checkbox" checked=roles_state.check_all />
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
    let input_select_role_value = NodeRef::new();
    let role_id = move || role.with(|v| v.id);
    let role_id_untracked = move || role.with_untracked(|v| v.id);
    let role_name = move || role.with(|v| v.name.clone());
    let role_selector_id = move || format!("{}_selector", role_name());

    let on_role_value_add = move |_e: web_sys::Event| {
        let Some(role_value_elm): Option<HtmlSelectElement> =
            input_select_role_value.get_untracked()
        else {
            return;
        };
        let role_value = role_value_elm.value();
        trace!("role_value: {}", role_value);
        role_value_elm.set_selected_index(0);

        let Ok(role_value) = RoleValue::try_from(role_value) else {
            return;
        };

        let role_id = role_id_untracked();

        spawner.spawn(async move {
            roles_state.add_role_value(role_id, role_value).await;
        });
    };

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
            .map(|role_value| {
                view! { <RoleValueLabel spawner role roles_state role_value />}.into_any()
            })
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
                    <select on:change=on_role_value_add node_ref=input_select_role_value name=role_selector_id id=role_selector_id>
                        <option >"+ add role value"</option>
                        {role_values}
                    </select>
                }
                .into_any(),
            );
        }

        labels
    };

    //

    let id = move || format!("{}_checkbox", role_name());

    let row_is_checked_tracked = move || {
        let role_id = role_id();
        roles_state
            .checked_roles
            .with(|v| v.iter().any(|v| *v == role_id))
    };
    let is_checked = move || row_is_checked_tracked() || roles_state.check_all.get();

    let on_check_fn = move |_event| {
        let role_id = role_id_untracked();

        let is_checked = roles_state
            .checked_roles
            .with_untracked(|v| v.iter().any(|v| *v == role_id));

        trace!("on_check_fn {role_id} {is_checked}");

        if !is_checked {
            roles_state.add_checked(role_id);
        } else {
            roles_state.remove_checked(role_id);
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

    view! {
      <tr class=row_class>
        <td>
            <input on:change=on_check_fn type="checkbox" id=id.clone() name=id />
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
    #[prop(into)] role: Signal<Role>,
    #[prop(into)] role_value: Signal<RoleValue>,
) -> impl IntoView {
    let role_value_str = move || role_value.get().as_str();

    let on_remove_role_value = move |_| {
        let role_value = role_value.get_untracked();
        let role_id = role.with_untracked(|v| v.id);

        spawner.spawn(async move {
            roles_state.remove_role_value(role_id, role_value).await;
        });
    };

    let modal_text = move || format!("delete value \"{}\"?", role_value_str());

    view! {
        <p class="flex items-center gap-2 bg-base02 text-base05 font-bold rounded-md px-2 py-1" >
            {role_value_str}
            <Btn
                class="cursor-pointer"
                on_click=on_remove_role_value
                modal_enable=true
                modal_title="delete value"
                modal_text=modal_text
                 >
                <SVGTrash class="size-[1.1rem] text-base08 "/>
            </Btn>
        </p>
    }
}
