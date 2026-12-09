use crate::{PageState, Pfp};
use leptos::prelude::*;

#[component]
pub fn PfpAcc(
    #[prop(optional, into)] is_loading: Signal<bool>,
    #[prop(optional, into)] no_link: Signal<bool>,
    #[prop(optional, into)] class: Signal<String>,
) -> impl IntoView {
    let page = PageState::get();
    let username = move || page.acc_username.get();
    let hash = move || page.acc_pfp_hash.get();
    let state = move || page.acc_pfp_state.get();

    view! {
        <Pfp is_loading username state no_link hash=hash class=class/>
    }
}
