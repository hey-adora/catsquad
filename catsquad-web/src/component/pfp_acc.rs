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
    let proccesed = move || page.acc_pfp_state.get().is_active();

    view! {
        <Pfp is_loading username proccesed no_link hash=hash class=class/>
    }
}
