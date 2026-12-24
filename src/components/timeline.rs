use std::collections::BTreeMap;

use boxcam_core::labels::{COCO, color_for, count};
use boxcam_core::messages::Remembered;
use leptos::prelude::*;

use crate::app::Shared;
use crate::components::sightings::{moment, show};
use crate::components::ui::Swatch;
use crate::time;

const HOUR: i64 = 60 * 60 * 1000;
/// More rows would be too many to compare. The rest is in the list below it.
const MOST_ROWS: usize = 8;
const MOST_HOURS: i64 = 8;

/// The part of a day to show, in whole hours, and the hours to name.
fn hours(first: i64, last: i64) -> (i64, i64, Vec<i64>) {
    let shown = ((last - first) / HOUR + 1).max(1);
    let step = (shown + MOST_HOURS - 1) / MOST_HOURS;
    let marks = (0..shown).step_by(step as usize).map(|i| first + i * HOUR);
    (first, first + shown * HOUR, marks.collect())
}

/// One row per kind of object, with a bar for every time it was in view.
#[component]
pub fn Timeline(sightings: Vec<Remembered>) -> impl IntoView {
    let shared = Shared::get();
    let pointed = RwSignal::new(None::<String>);
    let first = sightings.iter().map(|r| r.sighting.from).min().unwrap_or(0);
    let last = sightings
        .iter()
        .map(|r| r.sighting.until)
        .max()
        .unwrap_or(0);
    let (start, end, marks) = hours(time::hour_of(first), last);
    let place = move |moment: i64| (moment - start) as f64 / (end - start) as f64 * 100.0;

    let mut rows: BTreeMap<usize, Vec<Remembered>> = BTreeMap::new();
    for remembered in sightings {
        let row = rows.entry(remembered.sighting.class).or_default();
        row.push(remembered);
    }
    let mut rows: Vec<_> = rows.into_iter().collect();
    rows.sort_by_key(|(_, row)| std::cmp::Reverse(row.len()));
    let more = rows.len().saturating_sub(MOST_ROWS);
    rows.truncate(MOST_ROWS);

    view! {
        <section class="rounded-card bg-surface px-6 py-5">
            <div class="mb-3 flex items-baseline justify-between gap-4">
                <h2 class="text-sm font-semibold">"When it was in view"</h2>
                <p class="truncate text-[13px] tabular-nums text-soft">
                    {move || pointed.get().unwrap_or_else(|| "Point at a bar to see when".into())}
                </p>
            </div>
            <div class="relative">
                <div class="absolute inset-y-0 right-0 left-32" aria-hidden="true">
                    {marks.into_iter().map(|mark| view! {
                        <div class="absolute inset-y-0 border-l border-line" style=format!("left: {}%", place(mark))>
                            <span class="absolute bottom-0 left-1.5 whitespace-nowrap text-[11px] tabular-nums text-faint">{time::clock(mark)}</span>
                        </div>
                    }).collect_view()}
                </div>
                <div class="relative flex flex-col pb-6">
                    {rows.into_iter().map(|(class, row)| {
                        let [r, g, b] = color_for(class);
                        view! {
                            <div class="flex h-9 items-center">
                                <span class="flex w-32 shrink-0 items-center gap-2.5 pr-3 text-sm">
                                    <Swatch class/>
                                    <span class="truncate first-letter:uppercase">{COCO[class]}</span>
                                </span>
                                <div class="relative h-full flex-1">
                                    {row.into_iter().map(|remembered| {
                                        let sighting = remembered.sighting;
                                        let left = place(sighting.from);
                                        let width = place(sighting.until) - left;
                                        let text = format!("{} at {}", count(class, sighting.most), moment(&sighting));
                                        let label = text.clone();
                                        let focused = text.clone();
                                        view! {
                                            <button
                                                aria-label=label
                                                class="group absolute inset-y-0 min-w-2.5 rounded-md"
                                                style=format!("left: {left}%; width: {width}%")
                                                on:mouseenter=move |_| pointed.set(Some(text.clone()))
                                                on:mouseleave=move |_| pointed.set(None)
                                                on:focus=move |_| pointed.set(Some(focused.clone()))
                                                on:click=move |_| show(shared, &remembered)
                                            >
                                                <span
                                                    class="absolute inset-x-px top-1/2 h-3 -translate-y-1/2 rounded transition-[height] duration-150 group-hover:h-5"
                                                    style=format!("background: rgb({r} {g} {b})")
                                                ></span>
                                            </button>
                                        }
                                    }).collect_view()}
                                </div>
                            </div>
                        }
                    }).collect_view()}
                </div>
            </div>
            {(more > 0).then(|| view! {
                <p class="mt-1 text-[13px] text-soft">{format!("And {more} more kinds, in the list below.")}</p>
            })}
        </section>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hours_fit_what_was_seen() {
        assert_eq!(hours(0, 60_000), (0, HOUR, vec![0]));
        assert_eq!(hours(0, HOUR + 1), (0, 2 * HOUR, vec![0, HOUR]));
        let (_, end, marks) = hours(0, 24 * HOUR - 1);
        assert_eq!((end, marks.len()), (24 * HOUR, 8));
    }
}
