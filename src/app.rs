use boxcam_core::messages::{ModelStatus, Network};
use leptos::html::Video;
use leptos::prelude::*;
use leptos::task::spawn_local;

use crate::alerts::Alerts;
use crate::components::lightbox::{Lightbox, Shown};
use crate::components::palette::Palette;
use crate::components::rail::Rail;
use crate::components::toasts::{ToastHost, Toasts};
use crate::components::ui::Spinner;
use crate::ipc;
use crate::media::camera::Camera;
use crate::pages::alerts::AlertsPage;
use crate::pages::gallery::GalleryPage;
use crate::pages::history::HistoryPage;
use crate::pages::live::LivePage;
use crate::pages::model::ModelPage;
use crate::pages::photo::PhotoPage;
use crate::pages::settings::SettingsPage;
use crate::settings::{Settings, settings};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Page {
    Live,
    Photo,
    History,
    Gallery,
    Alerts,
    Settings,
}

/// What more than one page needs.
#[derive(Clone, Copy)]
pub struct Shared {
    pub page: RwSignal<Page>,
    pub fullscreen: RwSignal<bool>,
    /// The networks that are there, from fast to accurate.
    pub networks: RwSignal<Vec<Network>>,
    /// Whether the camera is on.
    pub live: RwSignal<bool>,
    /// What the camera shows, on the live page.
    pub video: NodeRef<Video>,
    pub cameras: RwSignal<Vec<Camera>>,
    /// The id of the camera to use, or else the one the system prefers.
    pub camera: RwSignal<Option<String>>,
    /// How often per second the camera is looked at.
    pub speed: RwSignal<f64>,
    /// A small version of the newest photo or recording, as a data URL.
    pub capture: RwSignal<Option<String>>,
    /// Goes up when the history changes.
    pub history: RwSignal<u32>,
    /// The kind of object to look for in the history.
    pub find: RwSignal<Option<usize>>,
    pub shown: RwSignal<Option<Shown>>,
    pub palette: RwSignal<bool>,
}

impl Shared {
    fn provide() -> Self {
        let shared = Self {
            page: RwSignal::new(Page::Live),
            fullscreen: RwSignal::new(false),
            networks: RwSignal::new(Vec::new()),
            live: RwSignal::new(false),
            video: NodeRef::new(),
            cameras: RwSignal::new(Vec::new()),
            camera: RwSignal::new(None),
            speed: RwSignal::new(0.0),
            capture: RwSignal::new(None),
            history: RwSignal::new(0),
            find: RwSignal::new(None),
            shown: RwSignal::new(None),
            palette: RwSignal::new(false),
        };
        provide_context(shared);
        shared
    }

    pub fn get() -> Self {
        expect_context()
    }

    /// The wanted network, or else the closest one that is faster.
    pub fn network(&self, wanted: Network) -> Network {
        self.networks.with_untracked(|there| {
            let faster = there.iter().rev().find(|network| **network <= wanted);
            faster.or(there.first()).copied().unwrap_or(wanted)
        })
    }
}

#[component]
pub fn App() -> impl IntoView {
    Toasts::provide();
    Settings::provide();
    Alerts::provide();
    let shared = Shared::provide();
    let settings = settings();

    let model = RwSignal::new(None::<Result<ModelStatus, String>>);
    let load = move || {
        model.set(None);
        spawn_local(async move {
            let status = ipc::load_model().await;
            if let Ok(ModelStatus::Ready { networks }) = &status {
                shared.networks.set(networks.clone());
            }
            model.set(Some(status));
        });
    };
    load();
    spawn_local(async move {
        let keep = settings.get_untracked().keep_days;
        // Not being able to tidy up is no reason to bother anyone.
        if keep > 0 && ipc::forget_history(keep).await.is_ok() {
            shared.history.update(|version| *version += 1);
        }
    });

    let ready = Memo::new(move |_| matches!(model.get(), Some(Ok(ModelStatus::Ready { .. }))));
    let page = shared.page;

    view! {
        {move || {
            if ready.get() {
                return view! {
                    <div class="flex h-screen w-screen select-none overflow-hidden">
                        <Show when=move || !shared.fullscreen.get()>
                            <Rail/>
                        </Show>
                        <main class="relative min-w-0 flex-1">
                            // Always there, so the camera keeps watching.
                            <LivePage/>
                            {move || match page.get() {
                                Page::Live => ().into_any(),
                                Page::Photo => view! { <PhotoPage/> }.into_any(),
                                Page::History => view! { <HistoryPage/> }.into_any(),
                                Page::Gallery => view! { <GalleryPage/> }.into_any(),
                                Page::Alerts => view! { <AlertsPage/> }.into_any(),
                                Page::Settings => view! { <SettingsPage/> }.into_any(),
                            }}
                        </main>
                    </div>
                    <Lightbox/>
                    <Palette/>
                }.into_any();
            }
            match model.get() {
                None => view! {
                    <div class="grid h-screen place-items-center text-soft"><Spinner/></div>
                }.into_any(),
                Some(status) => view! {
                    <ModelPage status retry=Callback::new(move |()| load())/>
                }.into_any(),
            }
        }}
        <ToastHost/>
    }
}
