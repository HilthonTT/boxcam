use leptos::prelude::*;

use crate::app::Page;
use crate::components::icons::Icon;

/// Slim icon rail that expands on hover and while the keyboard is in it.
#[component]
pub fn Rail(page: RwSignal<Page>) -> impl IntoView {
    let items = [
        (Page::Live, "camera", "Live camera"),
        (Page::Photo, "photo", "Photo"),
    ];
    view! {
        <nav class="group/rail relative z-40 h-full w-[68px] shrink-0">
            <div class="absolute inset-y-0 left-0 flex w-[68px] flex-col gap-1 overflow-hidden bg-surface px-3 py-4 transition-[width] duration-150 ease-out group-hover/rail:w-52 group-has-[:focus-visible]/rail:w-52 group-hover/rail:shadow-2xl group-has-[:focus-visible]/rail:shadow-2xl group-hover/rail:shadow-black/50">
                <div class="mb-4 flex h-10 items-center gap-3 px-1">
                    <img src="/mark.svg" alt="" class="h-9 w-9 shrink-0" draggable="false"/>
                    <span class="whitespace-nowrap text-[15px] font-semibold tracking-tight opacity-0 transition-opacity duration-150 group-hover/rail:opacity-100 group-has-[:focus-visible]/rail:opacity-100">"boxcam"</span>
                </div>
                {items
                    .into_iter()
                    .map(|(target, icon, label)| view! {
                        <button
                            aria-label=label
                            aria-current=move || (page.get() == target).then_some("page")
                            class=move || if page.get() == target {
                                "flex h-10 shrink-0 items-center gap-3 rounded-xl bg-accent-bg px-3 text-accent-fg"
                            } else {
                                "flex h-10 shrink-0 items-center gap-3 rounded-xl px-3 text-muted transition-colors duration-150 hover:bg-hover hover:text-text"
                            }
                            on:click=move |_| page.set(target)
                        >
                            <Icon name=icon class="h-5 w-5 shrink-0"/>
                            <span class="whitespace-nowrap text-sm font-medium opacity-0 transition-opacity duration-150 group-hover/rail:opacity-100 group-has-[:focus-visible]/rail:opacity-100">{label}</span>
                        </button>
                    })
                    .collect_view()}
            </div>
        </nav>
    }
}
