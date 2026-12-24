use boxcam_core::labels::{COCO, count};
use boxcam_core::messages::Sighting;
use leptos::prelude::*;

use crate::app::{Page, Shared};
use crate::components::ui::{BUTTON, Swatch};
use crate::media::tracks::Group;
use crate::settings::settings;
use crate::time;

/// What is in view. A click on a kind of object singles it out.
#[component]
pub fn InView(
    #[prop(into)] groups: Signal<Vec<Group>>,
    only: RwSignal<Option<usize>>,
    /// What to say when there is nothing in view.
    #[prop(into)]
    nothing: Signal<&'static str>,
) -> impl IntoView {
    // A kind that is singled out stays, or there would be no way back.
    let classes = Memo::new(move |_| {
        let mut classes: Vec<usize> = groups.with(|all| all.iter().map(|g| g.class).collect());
        if let Some(only) = only.get()
            && !classes.contains(&only)
        {
            classes.push(only);
        }
        classes
    });
    let group = move |class| groups.with(|all| all.iter().find(|g| g.class == class).copied());
    view! {
        <section class="flex min-h-0 flex-col rounded-card bg-surface p-2">
            <h2 class="px-3 pt-2.5 pb-2 text-sm font-semibold">"In view"</h2>
            <div class="min-h-0 overflow-y-auto">
                <Show
                    when=move || !classes.get().is_empty()
                    fallback=move || view! { <p class="px-3 pb-3 text-sm text-soft">{nothing}</p> }
                >
                    <For each=move || classes.get() key=|class| *class let:class>
                        <button
                            title=move || if only.get() == Some(class) { "Show everything again" } else { "Show only this" }
                            aria-pressed=move || (only.get() == Some(class)).to_string()
                            class=move || {
                                let look = match only.get() {
                                    Some(only) if only == class => "bg-raised",
                                    Some(_) => "opacity-50 hover:bg-raised",
                                    None => "hover:bg-raised",
                                };
                                format!("rise flex h-11 w-full items-center gap-3 rounded-xl px-3 text-left text-[15px] font-medium transition-colors duration-150 {look}")
                            }
                            on:click=move |_| only.update(|only| {
                                *only = if *only == Some(class) { None } else { Some(class) };
                            })
                        >
                            <Swatch class/>
                            <span class="flex-1 first-letter:uppercase">
                                {move || count(class, group(class).map_or(0, |g| g.count))}
                            </span>
                            <span class="text-sm tabular-nums text-faint">
                                {move || group(class).map(|g| format!("{:.0}%", g.confidence * 100.0))}
                            </span>
                        </button>
                    </For>
                </Show>
            </div>
        </section>
    }
}

/// What came by since the app started, the newest first.
#[component]
pub fn Activity(#[prop(into)] sightings: Signal<Vec<Sighting>>) -> impl IntoView {
    let shared = Shared::get();
    let settings = settings();
    view! {
        <section class="flex min-h-0 flex-1 flex-col rounded-card bg-surface p-2">
            <h2 class="flex items-center justify-between px-3 pt-2.5 pb-2 text-sm font-semibold">
                "Activity"
                <button
                    class="font-medium text-soft transition-colors duration-150 hover:text-ink"
                    on:click=move |_| shared.page.set(Page::History)
                >"History"</button>
            </h2>
            <ul class="min-h-0 flex-1 overflow-y-auto">
                <Show when=move || sightings.with(Vec::is_empty)>
                    <li class="px-3 pb-3 text-sm leading-relaxed text-soft">"What comes and goes in front of the camera shows up here."</li>
                </Show>
                {move || sightings.get().into_iter().rev().map(|sighting| view! {
                    <li class="flex h-10 items-center gap-3 px-3 text-sm">
                        <Swatch class=sighting.class/>
                        <span class="flex-1 truncate first-letter:uppercase">{COCO[sighting.class]}</span>
                        <span class="tabular-nums text-faint">{time::clock(sighting.from)}</span>
                    </li>
                }).collect_view()}
            </ul>
            <Show when=move || !settings.get().remember>
                <div class="m-1 rounded-2xl bg-raised p-4 text-sm">
                    <p class="font-semibold">"Remember what you see?"</p>
                    <p class="mt-1 leading-relaxed text-soft">
                        "boxcam can keep a history with pictures, to look back or search in. It stays on this computer."
                    </p>
                    <button
                        class=format!("{BUTTON} mt-3 w-full !bg-hover")
                        on:click=move |_| settings.update(|s| s.remember = true)
                    >"Turn on history"</button>
                </div>
            </Show>
        </section>
    }
}
