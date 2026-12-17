use super::NsfwDetectorState;
use crate::Btn;
use crate::Errs;
use crate::PageState;
use crate::hook::Spawner;
use catsquad_client::XMLSender;
use catsquad_shared::RoleValue;
use leptos::prelude::*;
use web_sys::HtmlInputElement;

#[component]
pub fn NsfwDetectorSettings(
    spawner: Spawner,
    nsfw_detection_state: NsfwDetectorState<XMLSender>,
) -> impl IntoView {
    let page = PageState::get();

    let input_nsfw_score = NodeRef::new();
    let input_sfw_score = NodeRef::new();

    let error = move || nsfw_detection_state.err_general.get();
    let nsfw_score = move || nsfw_detection_state.nsfw_score.get();
    let sfw_score = move || nsfw_detection_state.sfw_score.get();

    let required_perms = [
        RoleValue::PermissionNsfwDetectorUpdateThresholds,
        RoleValue::PermissionNsfwDetectorGetThresholds,
    ];
    let has_perms = move || page.acc_contains_perms(&required_perms);
    let missing_perms = move || !has_perms();
    let missing_perms_untracked = move || !page.acc_contains_perms(&required_perms);
    let view_required_perms = move || {
        format!(
            "required perms {:?}, user perms {:?}",
            required_perms,
            page.acc_perms.get()
        )
    };

    Effect::new(move || {
        if missing_perms_untracked() {
            return;
        }

        spawner.spawn(async move {
            nsfw_detection_state.init().await;
        });
    });

    let on_save = move |_| {
        let (Some(nsfw_elm), Some(sfw_elm)): (Option<HtmlInputElement>, Option<HtmlInputElement>) = (
            input_nsfw_score.get_untracked(),
            input_sfw_score.get_untracked(),
        ) else {
            return;
        };

        let (Ok(nsfw_score), Ok(sfw_score)) = (
            nsfw_elm.value().parse::<f32>(),
            sfw_elm.value().parse::<f32>(),
        ) else {
            return;
        };

        spawner.spawn(async move {
            nsfw_detection_state.update(nsfw_score, sfw_score).await;
        });
    };

    let is_loading = move || spawner.is_busy.get();

    view! {
        <div class="bg-base01 flex flex-col gap-2 rounded-md p-2">
            <p>"nsfw detection settings"</p>
            <Errs error />
            <Show when=has_perms>
                <div class="flex gap-2">
                    <input
                        autocomplete="off"
                        id="input_nsfw_score"
                        name="input_nsfw_score"
                        placeholder="1.0"
                        type="number"
                        class="max-w-[5rem] bg-base02 rounded-md px-2 h-[2rem] "
                        node_ref=input_nsfw_score
                        value=nsfw_score
                        />
                    <input
                        autocomplete="off"
                        id="input_sfw_score"
                        name="input_sfw_score"
                        placeholder="1.0"
                        type="number"
                        class="max-w-[5rem] bg-base02 rounded-md px-2 h-[2rem] "
                        node_ref=input_sfw_score
                        value=sfw_score
                        />
                </div>
                <Btn on_click=on_save primary=true is_loading=is_loading >"Save"</Btn>
            </Show>
            <Show when=missing_perms>
                {view_required_perms}
            </Show>
        </div>
    }
}
