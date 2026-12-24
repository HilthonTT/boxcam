use boxcam_core::labels::{color_for, count};
use leptos::prelude::*;

use crate::media::tracks::Group;

/// Says what is in view, such as "2 people, 1 bus". Clicking on a part of it
/// singles out that kind of object.
#[component]
pub fn Readout(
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
    let number = move |class| {
        groups.with(|all| all.iter().find(|g| g.class == class).map_or(0, |g| g.count))
    };
    view! {
        <div class="wide max-h-[4.5rem] overflow-y-auto text-[22px] leading-9 font-semibold [scrollbar-width:none]">
            <Show
                when=move || !classes.get().is_empty()
                fallback=move || view! { <p class="text-faint">{nothing}</p> }
            >
                <For each=move || classes.get() key=|class| *class let:class>
                    <button
                        title=move || if only.get() == Some(class) { "Show everything again" } else { "Show only this" }
                        aria-pressed=move || (only.get() == Some(class)).to_string()
                        class="rise mr-5 inline-flex items-baseline gap-2 whitespace-nowrap transition-opacity duration-150 hover:opacity-100"
                        class:opacity-35=move || only.get().is_some_and(|only| only != class)
                        on:click=move |_| only.update(|only| {
                            *only = if *only == Some(class) { None } else { Some(class) };
                        })
                    >
                        <span class="h-3 w-3 shrink-0 rounded-[3px]" style=swatch(class)></span>
                        {move || count(class, number(class))}
                    </button>
                </For>
            </Show>
        </div>
    }
}

fn swatch(class: usize) -> String {
    let [r, g, b] = color_for(class);
    format!("background: rgb({r} {g} {b})")
}
