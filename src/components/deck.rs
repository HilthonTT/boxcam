use leptos::prelude::*;
use leptos::task::spawn_local;

use crate::app::{Page, Shared};
use crate::components::readout::Readout;
use crate::components::sheet::{CameraChoice, Sheet};
use crate::components::toasts::toasts;
use crate::components::ui::IconButton;
use crate::ipc;
use crate::media::tracks::Group;

/// The bar at the bottom: what is in view, the main buttons, and the rest.
#[component]
pub fn Deck(
    #[prop(into)] groups: Signal<Vec<Group>>,
    only: RwSignal<Option<usize>>,
    #[prop(into)] nothing: Signal<&'static str>,
    #[prop(optional)] camera: Option<CameraChoice>,
    /// Out of the way, while someone only watches in fullscreen.
    #[prop(optional, into)]
    asleep: Signal<bool>,
    /// More buttons next to the one for the settings.
    #[prop(optional, into)]
    actions: ViewFn,
    /// The main buttons, in the middle.
    children: Children,
) -> impl IntoView {
    let shared = Shared::get();
    let open = RwSignal::new(false);
    let keys = window_event_listener(leptos::ev::keydown, move |event| {
        if event.key() == "Escape" {
            open.set(false);
        }
    });
    on_cleanup(move || keys.remove());
    view! {
        <Show when=move || open.get()>
            <div class="fixed inset-0 z-10" on:click=move |_| open.set(false)></div>
        </Show>
        <footer class=move || {
            let place = if shared.fullscreen.get() { "absolute inset-x-0 bottom-0 bg-body/85" } else { "relative bg-body" };
            let hidden = if asleep.get() && !open.get() { "translate-y-full" } else { "" };
            format!("z-20 grid h-28 shrink-0 grid-cols-[1fr_auto_1fr] items-center gap-6 px-6 transition-transform duration-300 {place} {hidden}")
        }>
            <Readout groups only nothing/>
            <div class="flex items-center gap-4">{children()}</div>
            <div class="flex items-center justify-end gap-1">
                <nav class="mr-3 flex gap-4 text-sm font-semibold">
                    <PageButton page=Page::Live label="Camera"/>
                    <PageButton page=Page::Photo label="Photo"/>
                </nav>
                {actions.run()}
                <IconButton
                    icon="settings"
                    label="Settings"
                    active=open
                    on_click=Callback::new(move |()| open.update(|open| *open = !*open))
                />
            </div>
            <Show when=move || open.get()>
                <Sheet camera/>
            </Show>
        </footer>
    }
}

#[component]
fn PageButton(page: Page, label: &'static str) -> impl IntoView {
    let current = Shared::get().page;
    let chosen = move || current.get() == page;
    view! {
        <button
            aria-current=move || chosen().then_some("page")
            class=move || {
                let color = if chosen() { "border-focus text-ink" } else { "border-transparent text-soft hover:text-ink" };
                format!("h-8 border-b-2 transition-colors duration-150 {color}")
            }
            on:click=move |_| if current.get_untracked() != page { current.set(page) }
        >{label}</button>
    }
}

/// The newest photo or recording. Clicking on it opens its folder.
#[component]
pub fn LastCapture() -> impl IntoView {
    let shared = Shared::get();
    let toasts = toasts();
    let show = move |_| {
        spawn_local(async move {
            if let Err(error) = ipc::show_last_capture().await {
                toasts.error(error);
            }
        });
    };
    // Always takes the same room, so that nothing moves after the first photo.
    view! {
        <div class="h-12 w-12" aria-live="polite">
            {move || shared.capture.get().map(|capture| {
                let label = if capture.is_video { "Recording saved. Show in folder" } else { "Photo saved. Show in folder" };
                view! {
                    <button
                        title=label
                        aria-label=label
                        class="rise relative h-12 w-12 overflow-hidden rounded-control ring-2 ring-line transition-shadow duration-150 hover:ring-ink"
                        on:click=show
                    >
                        <img src=capture.preview alt="" class="h-full w-full object-cover"/>
                        {capture.is_video.then(|| view! {
                            <span class="absolute inset-0 grid place-items-center bg-black/30">
                                <svg viewBox="0 0 24 24" class="h-5 w-5" fill="#fff" aria-hidden="true"><path d="M8 5v14l11-7z"></path></svg>
                            </span>
                        })}
                    </button>
                }
            })}
        </div>
    }
}
