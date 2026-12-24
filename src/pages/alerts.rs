use boxcam_core::labels::COCO;
use leptos::prelude::*;

use crate::alerts::{Alert, Alerts};
use crate::components::icons::Icon;
use crate::components::ui::{Empty, FIELD, PageFrame, Swatch, Toggle};
use crate::components::zone::{ZoneEditor, ZoneMap};
use crate::time;

/// Kinds of objects that people are likely to want an alert for.
const SUGGESTED: [usize; 8] = [0, 16, 15, 2, 14, 24, 1, 7];

/// What to do when a certain kind of object comes into view.
#[component]
pub fn AlertsPage() -> impl IntoView {
    let alerts = Alerts::get();
    let text = RwSignal::new(String::new());
    // The alert of which the zone is being drawn.
    let editing = RwSignal::new(None::<usize>);
    // Only rebuild the cards when one is added or removed.
    let classes = Memo::new(move |_| {
        alerts
            .all
            .with(|alerts| alerts.iter().map(|alert| alert.class).collect::<Vec<_>>())
    });
    let choices = move || {
        let text = text.get().trim().to_lowercase();
        let all: Vec<usize> = if text.is_empty() {
            SUGGESTED.into()
        } else {
            (0..COCO.len())
                .filter(|class| COCO[*class].contains(&text))
                .collect()
        };
        let there = classes.get();
        all.into_iter()
            .filter(|class| !there.contains(class))
            .collect::<Vec<_>>()
    };
    view! {
        <PageFrame title="Alerts">
            <section class="rounded-card bg-surface p-6">
                <h2 class="font-semibold">"Tell me when I see"</h2>
                <p class="mt-1 text-sm text-soft">"Alerts work while the camera is on, also when boxcam is behind other windows."</p>
                <input
                    type="text"
                    aria-label="Kind of object"
                    placeholder="Any of 80 kinds, such as dog, cup or backpack"
                    class=format!("{FIELD} mt-4 max-w-md")
                    prop:value=text
                    on:input=move |event| text.set(event_target_value(&event))
                />
                <div class="mt-4 flex flex-wrap gap-2">
                    {move || choices().into_iter().map(|class| view! {
                        <button
                            class="flex h-9 items-center gap-2 rounded-full bg-raised px-4 text-sm font-medium transition-colors duration-150 hover:bg-hover"
                            on:click=move |_| {
                                alerts.add(class);
                                text.set(String::new());
                            }
                        >
                            <Swatch class/>
                            <span class="first-letter:uppercase">{COCO[class]}</span>
                        </button>
                    }).collect_view()}
                </div>
            </section>
            <Show
                when=move || !classes.get().is_empty()
                fallback=|| view! {
                    <Empty icon="bell" title="No alerts yet" text="Choose what to look out for, and boxcam tells you when it comes into view."/>
                }
            >
                <div class="grid grid-cols-[repeat(auto-fill,minmax(300px,1fr))] gap-4">
                    <For each=move || classes.get() key=|class| *class let:class>
                        <AlertCard class on_zone=Callback::new(move |()| editing.set(Some(class)))/>
                    </For>
                </div>
            </Show>
        </PageFrame>
        {move || editing.get().map(|class| view! {
            <ZoneEditor class on_close=Callback::new(move |()| editing.set(None))/>
        })}
    }
}

#[component]
fn AlertCard(class: usize, on_zone: Callback<()>) -> impl IntoView {
    let alerts = Alerts::get();
    let alert = move || {
        alerts
            .all
            .with(|alerts| alerts.iter().find(|alert| alert.class == class).cloned())
    };
    let is = move |part: fn(&Alert) -> bool| {
        Signal::derive(move || alert().is_some_and(|alert| part(&alert)))
    };
    let zone = Signal::derive(move || alert().and_then(|alert| alert.zone));
    let last = move || match alert().and_then(|alert| alert.last) {
        Some(last) => format!(
            "Last seen {}, {}",
            time::day(last).to_lowercase(),
            time::clock(last)
        ),
        None => "Not seen yet".into(),
    };
    view! {
        <article class="rise rounded-card bg-surface p-5">
            <header class="mb-4 flex items-center gap-3">
                <Swatch class/>
                <div class="min-w-0 flex-1">
                    <h3 class="truncate font-semibold first-letter:uppercase">{COCO[class]}</h3>
                    <p class="truncate text-[13px] text-soft">{last}</p>
                </div>
                <button
                    title="Remove alert"
                    aria-label="Remove alert"
                    class="grid h-9 w-9 place-items-center rounded-full text-soft transition-colors duration-150 hover:bg-hover hover:text-ink"
                    on:click=move |_| alerts.remove(class)
                ><Icon name="trash" class="h-[18px] w-[18px]"/></button>
            </header>
            <div class="flex flex-col gap-3">
                <Toggle
                    label="Show a notification"
                    value=is(|alert| alert.notify)
                    on_change=Callback::new(move |on| alerts.change(class, |alert| alert.notify = on))
                />
                <Toggle
                    label="Take a photo"
                    value=is(|alert| alert.photo)
                    on_change=Callback::new(move |on| alerts.change(class, |alert| alert.photo = on))
                />
                <button
                    class="flex items-center justify-between text-left text-sm"
                    title="Choose where to look"
                    on:click=move |_| on_zone.run(())
                >
                    "Where"
                    <span class="flex items-center gap-2.5 text-soft">
                        {move || if zone.get().is_some() { "In a zone" } else { "Everywhere" }}
                        <ZoneMap zone/>
                    </span>
                </button>
            </div>
        </article>
    }
}
