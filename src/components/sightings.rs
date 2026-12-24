use boxcam_core::labels::count;
use boxcam_core::messages::{Remembered, Sighting};
use leptos::prelude::*;

use crate::app::Shared;
use crate::components::icons::Icon;
use crate::components::lightbox::Shown;
use crate::components::ui::Swatch;
use crate::{ipc, time};

/// When it was and how long it took, such as "14:05, for 3 min".
pub fn moment(sighting: &Sighting) -> String {
    let length = time::length(sighting.until - sighting.from);
    format!("{}, for {length}", time::clock(sighting.from))
}

/// Shows the picture of a sighting in the whole window.
pub fn show(shared: Shared, remembered: &Remembered) {
    let sighting = &remembered.sighting;
    if let Some(picture) = &remembered.picture {
        shared.shown.set(Some(Shown {
            address: ipc::address_of(picture),
            title: count(sighting.class, sighting.most),
            text: format!("{}, {}", time::day(sighting.from), moment(sighting)),
        }));
    }
}

#[component]
pub fn SightingCard(
    remembered: Remembered,
    /// Whether to say which day it was.
    #[prop(optional)]
    with_day: bool,
) -> impl IntoView {
    let shared = Shared::get();
    let sighting = remembered.sighting;
    let picture = remembered.picture.as_deref().map(ipc::address_of);
    let when = if with_day {
        format!(
            "{}, {}",
            time::day(sighting.from),
            time::clock(sighting.from)
        )
    } else {
        moment(&sighting)
    };
    let is_missing = picture.is_none();
    view! {
        <button
            class="group flex flex-col overflow-hidden rounded-2xl bg-surface text-left transition-colors duration-150 hover:bg-raised disabled:hover:bg-surface"
            disabled=is_missing
            on:click=move |_| show(shared, &remembered)
        >
            <div class="grid aspect-video w-full place-items-center overflow-hidden bg-raised text-faint">
                {match picture {
                    Some(address) => view! {
                        <img src=address alt="" loading="lazy" draggable="false" class="h-full w-full object-cover"/>
                    }.into_any(),
                    None => view! { <Icon name="photo"/> }.into_any(),
                }}
            </div>
            <div class="flex w-full flex-col gap-0.5 px-4 py-3">
                <span class="flex items-center gap-2 text-sm font-semibold">
                    <Swatch class=sighting.class/>
                    <span class="truncate first-letter:uppercase">{count(sighting.class, sighting.most)}</span>
                </span>
                <span class="truncate text-[13px] tabular-nums text-soft">{when}</span>
            </div>
        </button>
    }
}
