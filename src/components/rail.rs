use leptos::prelude::*;

use crate::app::{Page, Shared};
use crate::components::icons::Icon;

/// The menu on the left.
#[component]
pub fn Rail() -> impl IntoView {
    let shared = Shared::get();
    view! {
        <nav class="flex w-[88px] shrink-0 flex-col items-center gap-1 border-r border-line py-5">
            <img src="/mark.svg" alt="boxcam" class="mb-5 h-10 w-10" draggable="false"/>
            <Item page=Page::Live icon="camera" label="Live"/>
            <Item page=Page::Photo icon="photo" label="Photo"/>
            <Item page=Page::History icon="history" label="History"/>
            <Item page=Page::Gallery icon="gallery" label="Gallery"/>
            <Item page=Page::Alerts icon="bell" label="Alerts"/>
            <div class="flex-1"></div>
            <button
                title="Search (Ctrl K)"
                class="flex w-[72px] flex-col items-center gap-1 rounded-2xl py-2 text-soft transition-colors duration-150 hover:text-ink"
                on:click=move |_| shared.palette.set(true)
            >
                <Icon name="search"/>
                <span class="text-[11px] font-medium">"Search"</span>
            </button>
            <Item page=Page::Settings icon="settings" label="Settings"/>
        </nav>
    }
}

#[component]
fn Item(page: Page, icon: &'static str, label: &'static str) -> impl IntoView {
    let shared = Shared::get();
    let chosen = move || shared.page.get() == page;
    view! {
        <button
            aria-current=move || chosen().then_some("page")
            class=move || {
                let color = if chosen() { "bg-raised text-ink" } else { "text-soft hover:text-ink" };
                format!("relative flex w-[72px] flex-col items-center gap-1 rounded-2xl py-2 transition-colors duration-150 {color}")
            }
            on:click=move |_| if shared.page.get_untracked() != page { shared.page.set(page) }
        >
            <Icon name=icon/>
            <span class="text-[11px] font-medium">{label}</span>
            // The camera stays on while other pages are open.
            <Show when=move || page == Page::Live && shared.live.get()>
                <span class="absolute top-2 right-5 h-2 w-2 rounded-full bg-live ring-2 ring-bg" title="The camera is on"></span>
            </Show>
        </button>
    }
}
