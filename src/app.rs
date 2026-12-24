use boxcam_core::messages::ModelStatus;
use leptos::prelude::*;
use leptos::task::spawn_local;

use crate::components::toasts::{ToastHost, Toasts};
use crate::components::ui::Spinner;
use crate::ipc;
use crate::media::recorder::Capture;
use crate::pages::live::LivePage;
use crate::pages::model::ModelPage;
use crate::pages::photo::PhotoPage;
use crate::settings::Settings;

#[derive(Clone, Copy, PartialEq)]
pub enum Page {
    Live,
    Photo,
}

/// What stays the same when another page opens.
#[derive(Clone, Copy)]
pub struct Shared {
    pub page: RwSignal<Page>,
    /// Whether the camera should be on whenever its page is open.
    pub camera_wanted: RwSignal<bool>,
    pub fullscreen: RwSignal<bool>,
    /// The newest photo or recording.
    pub capture: RwSignal<Option<Capture>>,
}

impl Shared {
    pub fn get() -> Self {
        expect_context()
    }
}

#[component]
pub fn App() -> impl IntoView {
    Toasts::provide();
    Settings::provide();
    let page = RwSignal::new(Page::Live);
    provide_context(Shared {
        page,
        camera_wanted: RwSignal::new(false),
        fullscreen: RwSignal::new(false),
        capture: RwSignal::new(None),
    });

    let model = RwSignal::new(None::<Result<ModelStatus, String>>);
    let load = move || {
        model.set(None);
        spawn_local(async move { model.set(Some(ipc::load_model().await)) });
    };
    load();

    // Only rebuild the page when it changes, as that switches off the camera.
    let ready = Memo::new(move |_| matches!(model.get(), Some(Ok(ModelStatus::Ready { .. }))));

    view! {
        <main class="h-screen w-screen select-none overflow-hidden">
            {move || {
                if ready.get() {
                    return match page.get() {
                        Page::Live => view! { <LivePage/> }.into_any(),
                        Page::Photo => view! { <PhotoPage/> }.into_any(),
                    };
                }
                match model.get() {
                    None => view! {
                        <div class="grid h-full place-items-center text-focus"><Spinner/></div>
                    }.into_any(),
                    Some(status) => view! {
                        <ModelPage status retry=Callback::new(move |()| load())/>
                    }.into_any(),
                }
            }}
        </main>
        <ToastHost/>
    }
}
