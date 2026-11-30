use super::UsersState;
use crate::hook::Spawner;
use catsquad_client::XMLSender;
use catsquad_log::prelude::*;
use leptos::prelude::*;
use wasm_bindgen::JsCast;
use web_sys::{HtmlInputElement, HtmlTextAreaElement};

#[component]
pub fn UserTableRows(spawner: Spawner, users_state: UsersState<XMLSender>) -> impl IntoView {
    let view_users = move || {
        let user_len = users_state.users.with(|v| v.len());

        (0..user_len)
            .into_iter()
            .map(|i: usize| {
                view! {
                    <UserTableRow spawner users_state index=i/>
                }
            })
            .collect_view()
    };

    view! {
        {view_users}
    }
}

#[component]
pub fn UserTableRow(
    spawner: Spawner,
    users_state: UsersState<XMLSender>,
    index: usize,
    // user: UserSearchRes,
) -> impl IntoView {
    // TODO instead of bool, check array directly if the user is added
    // let checked = RwSignal::new(false);

    let username_tracked = move || {
        users_state
            .users
            .with(|v| v.get(index).map(|v| v.username.clone()))
            .unwrap_or_default()
    };
    let username_untracked = move || {
        users_state
            .users
            .with_untracked(|v| v.get(index).map(|v| v.username.clone()))
            .unwrap_or_default()
    };
    let state = move || {
        users_state
            .users
            .with(|v| v.get(index).map(|v| v.state.clone()))
            .unwrap_or_default()
    };
    let email = move || {
        users_state
            .users
            .with(|v| v.get(index).map(|v| v.email.clone()))
            .unwrap_or_default()
    };
    let likes = move || {
        users_state
            .users
            .with(|v| v.get(index).map(|v| v.likes.clone()))
            .unwrap_or_default()
    };
    let followers = move || {
        users_state
            .users
            .with(|v| v.get(index).map(|v| v.followers.clone()))
            .unwrap_or_default()
    };
    let following = move || {
        users_state
            .users
            .with(|v| v.get(index).map(|v| v.following.clone()))
            .unwrap_or_default()
    };
    let support = move || {
        users_state
            .users
            .with(|v| v.get(index).map(|v| v.support.clone()))
            .unwrap_or_default()
    };
    let aboutme = move || {
        users_state
            .users
            .with(|v| v.get(index).map(|v| v.aboutme.clone()))
            .unwrap_or_default()
    };
    let ip = move || {
        users_state
            .users
            .with(|v| v.get(index).map(|v| v.ip.clone()))
            .unwrap_or_default()
    };
    let agent = move || {
        users_state
            .users
            .with(|v| v.get(index).map(|v| v.agent.clone()))
            .unwrap_or_default()
    };

    let roles = move || {
        let roles_all = users_state.roles_all.get();
        let ids = users_state
            .users
            .with(|v| v.get(index).map(|v| v.roles_ids.clone()))
            .unwrap_or_default();

        let output = ids
            .into_iter()
            .map(|role_id| {
                let role_name = roles_all
                    .iter()
                    .find(|role| role.id == role_id)
                    .map(|role| role.name.clone());

                (role_id, role_name)
            })
            .fold(String::new(), |mut output, (role_id, role_name)| {
                if let Some(role_name) = role_name {
                    output.push_str(role_name.as_str());
                } else {
                    output.push_str(format!("<missing role {role_id}>").as_str());
                };
                output.push(',');

                output
            });

        output
    };

    let input_role_names = NodeRef::new();

    let on_role_change = move |_| {
        let Some(input_role_names_elm): Option<HtmlTextAreaElement> =
            input_role_names.get_untracked()
        else {
            return;
        };

        // let roles_all = users_state.roles_all.get_untracked();
        // let role_names = input_role_names_elm.value();
        // let role_names = role_names.trim();
        // let role_names = role_names.split(',');
        // let role_ids = role_names
        //     .into_iter()
        //     .map(|role_name| roles_all.iter().find(|role| role.name == role_name).map(|v| v.));

        trace!("hello role change");
    };

    let id = move || format!("{}_checkbox", username_tracked());
    let row_is_checked_tracked = move || {
        users_state.checked_usernames.with(|v| {
            let username = username_tracked();
            v.iter().any(|v| *v == username)
        })
    };
    let is_checked = move || row_is_checked_tracked() || users_state.check_all.get();

    let on_check_fn = move |_event| {
        let username = username_untracked();
        let is_checked = users_state
            .checked_usernames
            .with_untracked(|v| v.iter().any(|v| *v == username));

        trace!("on_check_fn {username} {is_checked}");

        if !is_checked {
            users_state.add_checked_username(username);
        } else {
            users_state.remove_checked_username(username);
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
            <td>{ip}</td>
            <td>{username_tracked}</td>
            <td>{state}</td>
            <td>{email}</td>
            <td>{likes}</td>
            <td>{followers}</td>
            <td>{following}</td>
            <td>
                <textarea class="whitespace-nowrap" rows=1 cols=20>
                    {agent}
                </textarea>
            </td>
            <td>
                <textarea on:change=on_role_change node_ref=input_role_names class="whitespace-nowrap" rows=1 cols=20>
                    {roles}
                </textarea>
            </td>
            <td>
                <textarea class="whitespace-nowrap" rows=1 cols=20>
                    {support}
                </textarea>
            </td>
            <td>
                <textarea class="whitespace-nowrap" rows=1 cols=20>
                    {aboutme}
                </textarea>
            </td>
          </tr>
    }
}
