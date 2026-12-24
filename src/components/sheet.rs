use leptos::prelude::*;

use crate::components::ui::{Segments, Slider, Toggle};
use crate::media::camera::Camera;
use crate::media::recorder;
use crate::settings::settings;

/// The part of the settings that is only about the camera.
#[derive(Clone, Copy)]
pub struct CameraChoice {
    pub cameras: RwSignal<Vec<Camera>>,
    pub chosen: RwSignal<Option<String>>,
    pub choose: Callback<String>,
    /// How often per second it looks for objects.
    pub speed: Signal<f64>,
}

/// The settings, just above the bar at the bottom.
#[component]
pub fn Sheet(camera: Option<CameraChoice>) -> impl IntoView {
    let settings = settings();
    view! {
        <div
            role="dialog"
            aria-label="Settings"
            class="rise absolute right-5 bottom-full z-30 mb-3 flex w-80 flex-col gap-5 rounded-2xl bg-raised p-5 shadow-[0_12px_40px_rgb(0_0_0/0.5)]"
        >
            {camera.map(|camera| view! { <CameraSettings camera/> })}
            <Slider
                label="Minimum certainty"
                min=10
                max=90
                value=Signal::derive(move || (settings.get().min_confidence * 100.0).round() as u32)
                on_change=Callback::new(move |percent: u32| {
                    settings.update(|s| s.min_confidence = percent as f32 / 100.0);
                })
            />
            <Toggle
                label="Show certainty on labels"
                value=Signal::derive(move || settings.get().show_confidence)
                on_change=Callback::new(move |on| settings.update(|s| s.show_confidence = on))
            />
            {camera.map(|_| view! {
                <Toggle
                    label="Mirror the camera"
                    value=Signal::derive(move || settings.get().mirrored)
                    on_change=Callback::new(move |on| settings.update(|s| s.mirrored = on))
                />
                <Shortcuts/>
            })}
        </div>
    }
}

#[component]
fn CameraSettings(camera: CameraChoice) -> impl IntoView {
    let settings = settings();
    view! {
        <Show when=move || { camera.cameras.get().len() > 1 }>
            <label class="flex flex-col gap-2 text-sm">
                "Camera"
                <select
                    class="h-10 w-full cursor-pointer appearance-none truncate rounded-control bg-body px-3 text-sm text-ink"
                    on:change=move |event| camera.choose.run(event_target_value(&event))
                >
                    {move || camera.cameras.get().into_iter().map(|one| {
                        let id = one.id.clone();
                        view! {
                            <option
                                value=one.id
                                selected=move || camera.chosen.get().as_ref() == Some(&id)
                            >{one.name}</option>
                        }
                    }).collect_view()}
                </select>
            </label>
        </Show>
        <div class="flex flex-col gap-2 text-sm">
            <span class="flex justify-between">
                "Detection"
                <Show when=move || { camera.speed.get() > 0.0 }>
                    <span class="tabular-nums text-soft">
                        {move || format!("{:.0} times per second", camera.speed.get())}
                    </span>
                </Show>
            </span>
            <Segments
                options=vec![(320, "Fast"), (480, "Balanced"), (640, "Sharp")]
                value=Signal::derive(move || settings.get().input_size)
                on_change=Callback::new(move |size| settings.update(|s| s.input_size = size))
            />
        </div>
    }
}

#[component]
fn Shortcuts() -> impl IntoView {
    let record = recorder::is_supported().then_some(("R", "Record"));
    let keys = [("P", "Photo"), ("M", "Mirror"), ("F", "Fullscreen")];
    view! {
        <ul class="flex flex-wrap gap-x-4 gap-y-2 text-xs text-soft">
            {record
                .into_iter()
                .chain(keys)
                .map(|(key, action)| view! {
                    <li class="flex items-center gap-1.5">
                        <kbd class="grid h-5 min-w-5 place-items-center rounded-[5px] bg-pressed px-1 font-sans font-semibold text-ink">{key}</kbd>
                        {action}
                    </li>
                })
                .collect_view()}
        </ul>
    }
}
