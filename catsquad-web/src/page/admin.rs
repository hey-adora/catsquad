use crate::{
    ModalConfirm, Nav, PageState, hook::Spawner, page::create_client, page_state::CurrentRoute,
};
use catsquad_shared::{link_relative_admin, link_relative_admin_roles, link_relative_admin_users};
use catsquad_web_utils::turnary::Turnary;
use leptos::prelude::*;

mod component_roles_table;
mod component_user_table_rows;
mod component_users_table;
mod component_users_table_control;
mod roles_state;
mod users_state;

use component_roles_table::RolesTable;
use component_user_table_rows::UserTableRows;
use component_users_table::UsersTable;
use component_users_table_control::UserTableControls;
use leptos_router::hooks::use_location;
use roles_state::RolesState;
use users_state::UsersState;

#[component]
pub fn Admin() -> impl IntoView {
    // TODO show thier last comment and like count, comment count, etc
    let location = use_location();
    let page = PageState::get();

    let spawner = Spawner::new();
    let users_state = UsersState::new(create_client());
    let roles_state = RolesState::new(create_client());

    let current_route = page.current_route(location);

    let when_tab_none = move || match current_route.get() {
        CurrentRoute::Admin => true,
        _ => false,
    };

    let when_tab_users = move || match current_route.get() {
        CurrentRoute::AdminUsers => true,
        _ => false,
    };

    let when_tab_roles = move || match current_route.get() {
        CurrentRoute::AdminRoles => true,
        _ => false,
    };

    let class_side = "rounded-lg self-center text-[1.2rem] px-4 py-2 font-bold ";

    let class_side_none = move || {
        format!(
            "{} {}",
            class_side,
            when_tab_none().either("bg-base05 text-base01", "bg-base02")
        )
    };

    let class_side_user = move || {
        format!(
            "{} {}",
            class_side,
            when_tab_users().either("bg-base05 text-base01", "bg-base02")
        )
    };

    let class_side_roles = move || {
        format!(
            "{} {}",
            class_side,
            when_tab_roles().either("bg-base05 text-base01", "bg-base02")
        )
    };

    view! {
        <main class="">
            <Nav/>
            <ModalConfirm/>
            <div class="px-4 gap-4 grid grid-cols-[auto_1fr]">

                <div class="bg-base01 flex flex-col gap-4 px-2 py-3 bg-base01 rounded-lg">
                    <a href=link_relative_admin class=class_side_none >"*"</a>
                    <a href=link_relative_admin_users class=class_side_user >"U"</a>
                    <a href=link_relative_admin_roles class=class_side_roles >"R"</a>
                </div>

                <Show when=when_tab_none>
                    "admin"
                </Show>

                <Show when=when_tab_roles>
                    <RolesTable spawner roles_state />
                </Show>

                <Show when=when_tab_users>
                    <UsersTable spawner users_state />
                </Show>

            </div>
        </main>
    }
}
