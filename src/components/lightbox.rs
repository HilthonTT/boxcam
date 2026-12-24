use leptos::prelude::*;

use crate::app::Shared;
use crate::components::ui::IconButton;

/// A picture that fills the window.
#[derive(Clone, PartialEq)]
pub struct Shown {
    pub address: String,
    pub title: String,
    pub text: String,
}

#[component]
pub fn Lightbox() -> impl IntoView {
    let shown = Shared::get().shown;
    let keys = window_event_listener(leptos::ev::keydown, move |event| {
        if event.key() == "Escape" && shown.with_untracked(Option::is_some) {
            shown.set(None);
        }
    });
    on_cleanup(move || keys.remove());
    move || {
        shown.get().map(|Shown { address, title, text }| {
            let label = title.clone();
            view! {
            <div
                role="dialog"
                aria-label=label
                class="fixed inset-0 z-40 flex flex-col bg-bg p-6"
                on:click=move |_| shown.set(None)
            >
                <div class="flex items-center gap-4 pb-4">
                    <div class="min-w-0 flex-1">
                        <p class="truncate font-semibold first-letter:uppercase">{title}</p>
                        <p class="truncate text-sm text-soft">{text}</p>
                    </div>
                    <IconButton icon="close" label="Close" on_click=Callback::new(move |()| shown.set(None))/>
                </div>
                <img src=address alt="" class="rise min-h-0 flex-1 object-contain"/>
            </div>
        }})
    }
}
