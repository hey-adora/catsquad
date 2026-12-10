use super::{UserTableControls, UserTableRows, UsersState};
use crate::Errs;
use crate::hook::Spawner;
use catsquad_client::XMLSender;
use leptos::prelude::*;

#[component]
pub fn UsersTable(spawner: Spawner, users_state: UsersState<XMLSender>) -> impl IntoView {
    Effect::new(move || {
        spawner.spawn(async move {
            users_state.init().await;
        });
    });

    let on_check_all_fn = move |_| {
        users_state.check_all.update(|v| *v = !*v);
    };

    let when_is_loading = move || spawner.is_busy.get();
    let when_is_not_loading = move || !when_is_loading();
    let view_user_count = move || users_state.users.with(|v| v.len());

    view! {
        <div class="flex flex-col gap-2 ">

            <h2 class="font-bold text-[1.1rem] text-base06">"Users * "{view_user_count}</h2>

            <Errs error=users_state.err_fetch  />
            <Errs error=users_state.err_remove  />
            <Errs error=users_state.err_state  />
            <Errs error=users_state.err_roles  />

            <UserTableControls users_state spawner />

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
                                    <input  type="checkbox" id="user_table_checkbox" name="user_table_checkbox" on:change=on_check_all_fn checked=users_state.check_all />
                                </th>
                                <th>"ip"</th>
                                <th>"username"</th>
                                <th>"state"</th>
                                <th>"email"</th>
                                <th>"likes"</th>
                                <th>"followers"</th>
                                <th>"following"</th>
                                <th>"agent"</th>
                                <th>"roles"</th>
                                <th>"support"</th>
                                <th>"aboutme"</th>
                              </tr>
                          </thead>
                          <tbody>
                              <UserTableRows users_state spawner />
                          </tbody>
                        </table>
                    </div>
                </div>
            </Show>
        </div>
    }
}
