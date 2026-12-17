use crate::{
    ModalConfirm, Nav, PageState, hook::Spawner, page::create_client, page_state::CurrentRoute,
};
use catsquad_shared::{
    RoleValue, link_relative_admin, link_relative_admin_images, link_relative_admin_roles,
    link_relative_admin_users,
};
use catsquad_web_utils::turnary::Turnary;
use leptos::prelude::*;

mod component_images_table;
mod component_nsfw_detector_settings;
mod component_roles_table;
mod component_user_table_rows;
mod component_users_table;
mod component_users_table_control;
mod images_state;
mod nsfw_detector_state;
mod roles_state;
mod users_state;

use component_images_table::ImagesTable;
use component_nsfw_detector_settings::NsfwDetectorSettings;
use component_roles_table::RolesTable;
use component_user_table_rows::UserTableRows;
use component_users_table::UsersTable;
use component_users_table_control::UserTableControls;
use images_state::ImagesState;
use leptos_router::hooks::use_location;
use nsfw_detector_state::NsfwDetectorState;
use roles_state::RolesState;
use users_state::UsersState;

#[component]
pub fn Admin() -> impl IntoView {
    // TODO show thier last comment and like count, comment count, etc
    let location = use_location();
    let page = PageState::get();

    let spawner = Spawner::new();
    let images_state = ImagesState::new(create_client());
    let users_state = UsersState::new(create_client());
    let roles_state = RolesState::new(create_client());
    let nsfw_detection_state = NsfwDetectorState::new(create_client());

    let current_route = page.current_route(location);

    let required_perms_for_images_tab = [RoleValue::PermissionImageSearch];

    let required_perms_for_users_tab = [
        RoleValue::PermissionUserSearch,
        RoleValue::PermissionUserUserUpdateState,
        RoleValue::PermissionUserRemoveByUsername,
        RoleValue::PermissionRoleAdd,
        RoleValue::PermissionRoleRemove,
    ];
    let required_perms_for_roles_tab = [
        RoleValue::PermissionRoleAdd,
        RoleValue::PermissionRoleRemove,
        RoleValue::PermissionRoleOrd,
        RoleValue::PermissionRoleUpdateValue,
    ];

    let has_perms_images_tab = move || page.acc_contains_perms(&required_perms_for_images_tab);
    let has_perms_user_tab = move || page.acc_contains_perms(&required_perms_for_users_tab);
    let has_perms_roles_tab = move || page.acc_contains_perms(&required_perms_for_roles_tab);

    let missing_perms_images_tab = move || !has_perms_images_tab();
    let missing_perms_user_tab = move || !has_perms_user_tab();
    let missing_perms_roles_tab = move || !has_perms_roles_tab();

    let view_required_perms_for_images_tab = move || {
        format!(
            "required perms {:?}, user perms {:?}",
            required_perms_for_images_tab,
            page.acc_perms.get()
        )
    };

    let view_required_perms_for_users_tab = move || {
        format!(
            "required perms {:?}, user perms {:?}",
            required_perms_for_users_tab,
            page.acc_perms.get()
        )
    };

    let view_required_perms_for_roles_tab = move || {
        format!(
            "required perms {:?}, user perms {:?}",
            required_perms_for_roles_tab,
            page.acc_perms.get()
        )
    };

    let when_tab_none = move || match current_route.get() {
        CurrentRoute::Admin => true,
        _ => false,
    };

    let when_tab_images = move || match current_route.get() {
        CurrentRoute::AdminImages => true,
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

    view! {
        <main class="">
            <Nav/>
            <ModalConfirm/>
            <div class="px-4 gap-4 grid grid-cols-[auto_1fr]">

                <div class="bg-base01 flex flex-col gap-4 px-2 py-3 bg-base01 rounded-lg">
                    <SidebarLink is_active=when_tab_none disabled=false href=link_relative_admin>"*"</SidebarLink>
                    <SidebarLink is_active=when_tab_images disabled=missing_perms_images_tab href=link_relative_admin_images>"I"</SidebarLink>
                    <SidebarLink is_active=when_tab_users disabled=missing_perms_user_tab href=link_relative_admin_users>"U"</SidebarLink>
                    <SidebarLink is_active=when_tab_roles disabled=missing_perms_roles_tab href=link_relative_admin_roles>"R"</SidebarLink>
                </div>

                <Show when=when_tab_none>
                    <div class="flex gap-2 flex-wrap place-items-start">
                        <NsfwDetectorSettings spawner nsfw_detection_state />
                    </div>
                </Show>

                <Show when=when_tab_images>
                    <Show when=has_perms_images_tab fallback=move || view!{<p>{view_required_perms_for_images_tab}</p>}>
                        <ImagesTable spawner images_state />
                    </Show>
                </Show>

                <Show when=when_tab_users>
                    <Show when=has_perms_user_tab fallback=move || view!{<p>{view_required_perms_for_users_tab}</p>}>
                        <UsersTable spawner users_state />
                    </Show>
                </Show>

                <Show when=when_tab_roles>
                    <Show when=has_perms_roles_tab fallback=move || view!{<p>{view_required_perms_for_roles_tab}</p>}>
                        <RolesTable spawner roles_state />
                    </Show>
                </Show>

            </div>
        </main>
    }
}

#[component]
pub fn SidebarLink(
    #[prop(into)] href: Signal<String>,
    #[prop(into)] is_active: Signal<bool>,
    #[prop(into)] disabled: Signal<bool>,
    children: ChildrenFn,
) -> impl IntoView {
    let is_disabled = move || disabled.get();
    let is_enabled = move || !is_disabled();

    let class_side = "rounded-lg self-center text-[1.2rem] px-4 py-2 font-bold ";
    let class_side = move || {
        format!(
            "{} {}",
            class_side,
            if is_enabled() {
                is_active.get().either("bg-base05 text-base01", "bg-base02")
            } else {
                "bg-base03 text-base01"
            }
        )
    };

    let href = move || {
        if is_enabled() {
            href.get()
        } else {
            "".to_string()
        }
    };

    view! {
        <a href=href class=class_side >{children()}</a>
    }
}
