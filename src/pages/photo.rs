use leptos::html::{Canvas, Img, Input};
use leptos::prelude::*;
use leptos::task::spawn_local;
use web_sys::{DragEvent, File, Url};

use crate::components::icons::Icon;
use crate::components::panel::Panel;
use crate::components::toasts::toasts;
use crate::components::ui::{BUTTON, BUTTON_PRIMARY, Spinner, Toggle};
use crate::ipc;
use crate::media::frame::Grabber;
use crate::media::overlay::{self, Found};
use crate::media::{Picture, recorder};
use crate::settings::{Values, settings};

/// Photos don't move, so there is time to look at them properly.
const INPUT_SIZE: u32 = 640;

/// Finds the objects in one photo.
#[component]
pub fn PhotoPage() -> impl IntoView {
    let toasts = toasts();
    let settings = settings();
    let look = move || Values {
        input_size: INPUT_SIZE,
        mirrored: false,
        ..settings.get()
    };

    let url = RwSignal::new(None::<String>);
    let loaded = RwSignal::new(false);
    let busy = RwSignal::new(false);
    let found = RwSignal::new(Found::default());
    let dragging = RwSignal::new(false);
    let image = NodeRef::<Img>::new();
    let canvas = NodeRef::<Canvas>::new();
    let input = NodeRef::<Input>::new();

    let release = move || {
        if let Some(old) = url.try_get_untracked().flatten() {
            let _ = Url::revoke_object_url(&old);
        }
    };
    on_cleanup(release);

    let open = move |file: File| match Url::create_object_url_with_blob(&file) {
        Ok(new) => {
            release();
            loaded.set(false);
            found.set(Found::default());
            url.set(Some(new));
        }
        Err(error) => toasts.error(ipc::describe(error)),
    };

    // Looks again when there is another photo or another minimum certainty.
    let wanted = Memo::new(move |_| loaded.get().then(|| look().min_confidence));
    let round = StoredValue::new(0u32);
    Effect::new(move |_| {
        let (Some(_), Some(image)) = (wanted.get(), image.get()) else {
            return;
        };
        round.update_value(|round| *round += 1);
        let this_round = round.get_value();
        let look = untrack(look);
        busy.set(true);
        spawn_local(async move {
            let result = detect(Picture::Photo(image), look).await;
            // The page may be gone, or a newer round may have started.
            if round.try_get_value() != Some(this_round) {
                return;
            }
            busy.set(false);
            match result {
                Ok(new) => found.set(new),
                Err(error) => toasts.error(error),
            }
        });
    });

    let width = RwSignal::new(0);
    let resized = window_event_listener(leptos::ev::resize, move |_| width.update(|w| *w += 1));
    on_cleanup(move || resized.remove());
    Effect::new(move |_| {
        width.track();
        let (found, look) = (found.get(), look());
        if let (Some(canvas), Some(image)) = (canvas.get(), image.get())
            && let Err(error) = overlay::draw(&canvas, &Picture::Photo(image), &found, look)
        {
            toasts.error(ipc::describe(error));
        }
    });

    let save = move |_| {
        let Some(image) = image.get_untracked() else {
            return;
        };
        let (found, look) = (found.get_untracked(), untrack(look));
        spawn_local(async move {
            match recorder::save_photo(&Picture::Photo(image), &found, look).await {
                Ok(path) => toasts.info(format!("Saved {path}")),
                Err(error) => toasts.error(error),
            }
        });
    };
    let choose = move |_| {
        if let Some(input) = input.get_untracked() {
            input.click();
        }
    };

    view! {
        <div
            class="flex h-full"
            on:dragover=move |event: DragEvent| {
                event.prevent_default();
                dragging.set(true);
            }
            on:dragleave=move |_| dragging.set(false)
            on:drop=move |event: DragEvent| {
                event.prevent_default();
                dragging.set(false);
                let files = event.data_transfer().and_then(|data| data.files());
                if let Some(file) = files.and_then(|files| files.get(0)) {
                    open(file);
                }
            }
        >
            <input
                node_ref=input
                type="file"
                accept="image/*"
                class="hidden"
                on:change=move |event| {
                    let input = event_target::<web_sys::HtmlInputElement>(&event);
                    if let Some(file) = input.files().and_then(|files| files.get(0)) {
                        open(file);
                    }
                    // So that choosing the same file again also counts.
                    input.set_value("");
                }
            />
            <div class="min-w-0 flex-1 p-4">
                <div class=move || if dragging.get() {
                    "relative h-full overflow-hidden rounded-card bg-surface ring-2 ring-accent"
                } else if url.get().is_some() {
                    "relative h-full overflow-hidden rounded-card bg-black"
                } else {
                    "relative h-full overflow-hidden rounded-card bg-surface"
                }>
                    {move || match url.get() {
                        None => view! {
                            <div class="animate-fade-in flex h-full flex-col items-center justify-center p-8 text-center">
                                <div class="mb-5 grid h-16 w-16 place-items-center rounded-2xl bg-accent-bg text-accent-fg">
                                    <Icon name="photo" class="h-8 w-8"/>
                                </div>
                                <h1 class="text-2xl font-semibold tracking-tight">"What's in your photo?"</h1>
                                <p class="mt-2 text-sm text-muted">"Drop a photo here, or choose one."</p>
                                <button class=format!("{BUTTON_PRIMARY} mt-6") on:click=choose>
                                    <Icon name="open" class="h-4 w-4"/>
                                    "Choose photo"
                                </button>
                            </div>
                        }.into_any(),
                        Some(url) => view! {
                            <img
                                node_ref=image
                                src=url
                                alt="Your photo"
                                class="absolute inset-0 h-full w-full object-contain"
                                draggable="false"
                                on:load=move |_| loaded.set(true)
                                on:error=move |_| toasts.error("This file isn't a photo that boxcam can open.")
                            />
                            <canvas node_ref=canvas class="pointer-events-none absolute inset-0 h-full w-full object-contain"></canvas>
                        }.into_any(),
                    }}
                    <Show when=move || busy.get()>
                        <div class="absolute top-4 left-4 rounded-full bg-black/60 p-2 backdrop-blur-md"><Spinner class="h-5 w-5"/></div>
                    </Show>
                </div>
            </div>
            <Panel found>
                <Toggle
                    label="Show certainty"
                    value=Signal::derive(move || settings.get().show_confidence)
                    on_change=Callback::new(move |on| settings.update(|s| s.show_confidence = on))
                />
                <div class="flex gap-2">
                    <button class=format!("{BUTTON} flex-1") on:click=choose>
                        <Icon name="open" class="h-4 w-4"/>
                        "Open"
                    </button>
                    <button class=format!("{BUTTON} flex-1") disabled=move || !loaded.get() on:click=save>
                        <Icon name="save" class="h-4 w-4"/>
                        "Save"
                    </button>
                </div>
            </Panel>
        </div>
    }
}

async fn detect(picture: Picture, look: Values) -> Result<Found, String> {
    let grabber = Grabber::new().map_err(ipc::describe)?;
    let frame = grabber
        .grab(&picture, look.input_size)
        .map_err(ipc::describe)?
        .ok_or("The photo is still loading")?;
    let report = ipc::detect(&frame, look).await?;
    Ok(Found {
        width: frame.width as f32,
        height: frame.height as f32,
        detections: report.detections,
    })
}
