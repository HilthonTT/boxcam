use boxcam_core::Rect;
use leptos::html::{Div, Video};
use leptos::prelude::*;
use web_sys::PointerEvent;

use crate::alerts::Alerts;
use crate::app::Shared;
use crate::components::ui::{BUTTON, BUTTON_PRIMARY};
use crate::settings::settings;

/// A zone that is smaller than this part of the picture is just a click.
const SMALLEST: f32 = 0.03;

/// The area between two corners, in any order and never outside the picture.
fn between(a: (f32, f32), b: (f32, f32)) -> Option<Rect> {
    let inside = |value: f32| value.clamp(0.0, 1.0);
    let area = Rect {
        left: inside(a.0.min(b.0)),
        top: inside(a.1.min(b.1)),
        right: inside(a.0.max(b.0)),
        bottom: inside(a.1.max(b.1)),
    };
    let is_big_enough = area.right - area.left >= SMALLEST && area.bottom - area.top >= SMALLEST;
    is_big_enough.then_some(area)
}

fn style(area: Rect) -> String {
    let percent = |value: f32| value * 100.0;
    format!(
        "left: {}%; top: {}%; width: {}%; height: {}%",
        percent(area.left),
        percent(area.top),
        percent(area.right - area.left),
        percent(area.bottom - area.top),
    )
}

/// Where the zone is, very small.
#[component]
pub fn ZoneMap(#[prop(into)] zone: Signal<Option<Rect>>) -> impl IntoView {
    let settings = settings();
    let place = move || {
        let zone = zone.get()?;
        let mirrored = settings.get().mirrored;
        Some(style(if mirrored { zone.mirrored() } else { zone }))
    };
    view! {
        <span class="relative block h-[18px] w-8 overflow-hidden rounded bg-hover">
            {move || match place() {
                Some(place) => view! { <span class="absolute bg-ink" style=place></span> }.into_any(),
                None => view! { <span class="absolute inset-0 bg-ink"></span> }.into_any(),
            }}
        </span>
    }
}

/// Lets someone draw the zone of an alert on what the camera sees now.
#[component]
pub fn ZoneEditor(class: usize, on_close: Callback<()>) -> impl IntoView {
    let shared = Shared::get();
    let alerts = Alerts::get();
    let mirrored = settings().get_untracked().mirrored;
    // The other way round too: mirroring twice changes nothing.
    let flip = move |area: Rect| if mirrored { area.mirrored() } else { area };

    let old = alerts.all.with_untracked(|alerts| {
        let alert = alerts.iter().find(|alert| alert.class == class);
        alert.and_then(|alert| alert.zone)
    });
    // As it is on the screen.
    let zone = RwSignal::new(old.map(flip));
    let start = RwSignal::new(None::<(f32, f32)>);
    let picture = NodeRef::<Div>::new();
    let preview = NodeRef::<Video>::new();
    Effect::new(move |_| {
        // The same camera a second time.
        if let (true, Some(preview), Some(video)) = (
            shared.live.get(),
            preview.get(),
            shared.video.get_untracked(),
        ) {
            preview.set_src_object(video.src_object().as_ref());
            // Starts by itself as well; this is for webviews that don't.
            let _ = preview.play();
        }
    });
    let keys = window_event_listener(leptos::ev::keydown, move |event| {
        if event.key() == "Escape" {
            on_close.run(());
        }
    });
    on_cleanup(move || keys.remove());

    let position = move |event: &PointerEvent| {
        let room = picture.get_untracked()?.get_bounding_client_rect();
        let part =
            |at: i32, from: f64, length: f64| ((f64::from(at) - from) / length.max(1.0)) as f32;
        Some((
            part(event.client_x(), room.left(), room.width()),
            part(event.client_y(), room.top(), room.height()),
        ))
    };
    let on_down = move |event: PointerEvent| {
        if event.button() != 0 {
            return;
        }
        // Keeps following the pointer outside the picture.
        if let Some(picture) = picture.get_untracked() {
            let _ = picture.set_pointer_capture(event.pointer_id());
        }
        start.set(position(&event));
    };
    let on_move = move |event: PointerEvent| {
        if let (Some(from), Some(to)) = (start.get_untracked(), position(&event))
            && let Some(area) = between(from, to)
        {
            zone.set(Some(area));
        }
    };
    let save = move |zone: Option<Rect>| {
        alerts.change(class, |alert| {
            alert.zone = zone.map(flip);
            // Nothing was seen there yet, so it can go off right away.
            alert.last = None;
        });
        on_close.run(());
    };

    view! {
        <div
            role="dialog"
            aria-label="Zone"
            class="fixed inset-0 z-40 flex flex-col items-center justify-center gap-5 bg-bg p-8"
        >
            <div class="text-center">
                <h2 class="text-lg font-semibold">"Where should boxcam look?"</h2>
                <p class="mt-1 text-sm text-soft">
                    "Drag over the picture. The alert goes off when the middle of a box is in the zone."
                </p>
            </div>
            <Show
                when=move || shared.live.get()
                fallback=|| view! {
                    <p class="rounded-card bg-surface px-8 py-16 text-sm text-soft">
                        "Turn on the camera first, to see what you draw on."
                    </p>
                }
            >
                <div
                    node_ref=picture
                    class="relative min-h-0 cursor-crosshair touch-none overflow-hidden rounded-card"
                    on:pointerdown=on_down
                    on:pointermove=on_move
                    on:pointerup=move |_| start.set(None)
                    on:pointercancel=move |_| start.set(None)
                >
                    <video
                        node_ref=preview
                        autoplay
                        playsinline
                        prop:muted=true
                        class="pointer-events-none block max-h-[calc(100vh-15rem)] max-w-full"
                        class:-scale-x-100=mirrored
                    ></video>
                    {move || zone.get().map(|area| view! {
                        // The shadow darkens everything around the zone.
                        <div
                            class="pointer-events-none absolute rounded-lg border-2 border-ink shadow-[0_0_0_9999px_rgb(0_0_0/0.55)]"
                            style=style(area)
                        ></div>
                    })}
                </div>
            </Show>
            <div class="flex gap-2">
                <button class=BUTTON on:click=move |_| on_close.run(())>"Cancel"</button>
                <button class=BUTTON on:click=move |_| save(None)>"Look everywhere"</button>
                <button
                    class=BUTTON_PRIMARY
                    disabled=move || zone.get().is_none()
                    on:click=move |_| save(zone.get_untracked())
                >"Use this zone"</button>
            </div>
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zones_can_be_drawn_in_any_direction() {
        let area = Rect {
            left: 0.25,
            top: 0.5,
            right: 0.75,
            bottom: 1.0,
        };
        assert_eq!(between((0.25, 0.5), (0.75, 1.0)), Some(area));
        assert_eq!(between((0.75, 1.5), (0.25, 0.5)), Some(area));
        assert_eq!(between((0.5, 0.5), (0.51, 0.9)), None);
    }
}
