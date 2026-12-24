use boxcam_core::messages::ModelStatus;
use leptos::prelude::*;
use leptos::task::spawn_local;

use crate::components::rail::Rail;
use crate::components::toasts::{ToastHost, Toasts};
use crate::components::ui::Spinner;
use crate::ipc;
use crate::pages::live::LivePage;
use crate::pages::model::ModelPage;
use crate::pages::photo::PhotoPage;
use crate::settings::Settings;

#[derive(Clone, Copy, PartialEq)]
pub enum Page {
    Live,
    Photo,
}

/// Whether only the camera is shown, on the whole screen.
#[derive(Clone, Copy)]
pub struct Immersive(pub RwSignal<bool>);

#[component]
pub fn App() -> impl IntoView {
    Toasts::provide();
    Settings::provide();
    let immersive = RwSignal::new(false);
    provide_context(Immersive(immersive));

    let page = RwSignal::new(Page::Live);
    let model = RwSignal::new(None::<Result<ModelStatus, String>>);
    let load = move || {
        model.set(None);
        spawn_local(async move { model.set(Some(ipc::load_model().await)) });
    };
    load();

    // Only rebuild the page when it changes, as that switches off the camera.
    let ready = Memo::new(move |_| matches!(model.get(), Some(Ok(ModelStatus::Ready))));

    view! {
        <div class="flex h-screen w-screen select-none overflow-hidden">
            <Show when=move || !immersive.get()>
                <Rail page/>
            </Show>
            <main class="min-w-0 flex-1">
                {move || {
                    if ready.get() {
                        return match page.get() {
                            Page::Live => view! { <LivePage/> }.into_any(),
                            Page::Photo => view! { <PhotoPage/> }.into_any(),
                        };
                    }
                    match model.get() {
                        None => view! {
                            <div class="grid h-full place-items-center"><Spinner/></div>
                        }.into_any(),
                        Some(status) => view! {
                            <ModelPage status retry=Callback::new(move |()| load())/>
                        }.into_any(),
                    }
                }}
            </main>
        </div>
        <ToastHost/>
    }
}
