use std::collections::BTreeMap;

use boxcam_core::Detection;
use boxcam_core::labels::{COCO, color_for};
use leptos::prelude::*;

use crate::components::icons::Icon;
use crate::components::ui::Slider;
use crate::media::overlay::Found;
use crate::settings::settings;

/// The column on the right: what is in view, and below it the controls.
#[component]
pub fn Panel(#[prop(into)] found: Signal<Found>, children: Children) -> impl IntoView {
    let settings = settings();
    let groups = Memo::new(move |_| group(&found.get().detections));
    let total = move || groups.get().iter().map(|group| group.count).sum::<usize>();
    view! {
        <aside class="flex w-72 shrink-0 flex-col gap-3 py-4 pr-4">
            <section class="flex min-h-0 flex-1 flex-col rounded-card bg-surface p-4">
                <h2 class="mb-3 flex items-center justify-between text-sm font-semibold">
                    "In view"
                    <span class="rounded-pill bg-raised px-2 py-0.5 text-xs font-medium tabular-nums text-muted">{total}</span>
                </h2>
                <div class="no-scrollbar min-h-0 flex-1 overflow-y-auto">
                    <Show
                        when=move || !groups.get().is_empty()
                        fallback=|| view! {
                            <div class="grid h-full place-items-center">
                                <div class="flex flex-col items-center gap-3 text-faint">
                                    <Icon name="box" class="h-8 w-8"/>
                                    <p class="text-sm">"Nothing recognised yet"</p>
                                </div>
                            </div>
                        }
                    >
                        <ul class="flex flex-col gap-1.5">
                            // Rows stay in place while their numbers change.
                            <For each=move || groups.get() key=|group| group.class let:group>
                                <Row class=group.class groups/>
                            </For>
                        </ul>
                    </Show>
                </div>
            </section>
            <section class="flex flex-col gap-4 rounded-card bg-surface p-4">
                <Slider
                    label="Minimum certainty"
                    min=10
                    max=90
                    value=Signal::derive(move || (settings.get().min_confidence * 100.0).round() as u32)
                    on_change=Callback::new(move |percent: u32| {
                        settings.update(|s| s.min_confidence = percent as f32 / 100.0);
                    })
                />
                {children()}
            </section>
        </aside>
    }
}

#[component]
fn Row(class: usize, groups: Memo<Vec<Group>>) -> impl IntoView {
    let [r, g, b] = color_for(class);
    let color = format!("rgb({r} {g} {b})");
    let this =
        move || groups.with(|groups| groups.iter().find(|group| group.class == class).cloned());
    let percent = move || this().map_or(0.0, |group| group.best * 100.0);
    let count = move || this().map_or(0, |group| group.count);
    view! {
        <li class="animate-fade-in rounded-xl bg-raised px-3 py-2.5">
            <div class="flex items-center gap-2.5 text-sm">
                <span class="h-2.5 w-2.5 shrink-0 rounded-full" style=format!("background: {color}")></span>
                <span class="min-w-0 flex-1 truncate font-medium first-letter:uppercase">{COCO[class]}</span>
                <Show when=move || { count() > 1 }>
                    <span class="text-xs tabular-nums text-muted">"×"{count}</span>
                </Show>
                <span class="w-9 text-right text-xs tabular-nums text-muted">{move || format!("{:.0}%", percent())}</span>
            </div>
            <div class="mt-2 h-1 overflow-hidden rounded-full bg-active">
                <div
                    class="h-full rounded-full transition-[width] duration-200 ease-out"
                    style=move || format!("background: {color}; width: {:.0}%", percent())
                ></div>
            </div>
        </li>
    }
}

/// All objects of the same kind.
#[derive(Clone, Debug, PartialEq)]
struct Group {
    class: usize,
    count: usize,
    /// Confidence of the most certain one.
    best: f32,
}

/// Always in the same order, so the list doesn't jump around.
fn group(detections: &[Detection]) -> Vec<Group> {
    let mut groups = BTreeMap::new();
    for detection in detections {
        let group = groups.entry(detection.class).or_insert(Group {
            class: detection.class,
            count: 0,
            best: 0.0,
        });
        group.count += 1;
        group.best = group.best.max(detection.confidence);
    }
    groups.into_values().collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use boxcam_core::Rect;

    #[test]
    fn objects_of_the_same_kind_are_counted_together() {
        let detection = |class, confidence| Detection {
            area: Rect {
                left: 0.0,
                top: 0.0,
                right: 1.0,
                bottom: 1.0,
            },
            class,
            confidence,
        };
        let groups = group(&[detection(5, 0.9), detection(0, 0.6), detection(0, 0.8)]);
        let group = |class, count, best| Group { class, count, best };
        assert_eq!(groups, [group(0, 2, 0.8), group(5, 1, 0.9)]);
    }
}
