use leptos::html::{Canvas, Video};
use leptos::prelude::*;
use leptos::task::spawn_local;
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::Closure;
use web_sys::MediaStream;

use crate::app::Immersive;
use crate::components::icons::Icon;
use crate::components::panel::Panel;
use crate::components::toasts::toasts;
use crate::components::ui::{BUTTON_PRIMARY, IconButton, Segments, Spinner, Toggle};
use crate::ipc;
use crate::media::camera::{self, Camera};
use crate::media::frame::Grabber;
use crate::media::overlay::{self, Found};
use crate::media::recorder::{self, Recorder};
use crate::media::{Picture, next_repaint};
use crate::settings::settings;

#[derive(Clone, Copy, PartialEq)]
enum Status {
    Off,
    Opening,
    On,
}

/// How fast detection goes, averaged over the last frames.
#[derive(Clone, Copy, Default, PartialEq)]
struct Speed {
    per_second: f64,
    milliseconds: f32,
}

/// Shows the camera, with a box around everything it recognises.
#[component]
pub fn LivePage() -> impl IntoView {
    let toasts = toasts();
    let settings = settings();
    let Immersive(immersive) = expect_context();

    let status = RwSignal::new(Status::Off);
    let problem = RwSignal::new(None::<String>);
    let cameras = RwSignal::new(Vec::<Camera>::new());
    let chosen = RwSignal::new(None::<String>);
    let found = RwSignal::new(Found::default());
    let speed = RwSignal::new(Speed::default());
    let recording_since = RwSignal::new(None::<f64>);
    let video = NodeRef::<Video>::new();
    let canvas = NodeRef::<Canvas>::new();
    let stream = StoredValue::new_local(None::<MediaStream>);
    let recorder = StoredValue::new_local(None::<Recorder>);
    // Goes up whenever the camera opens or closes, so that work which was
    // started for an earlier one knows that it should stop.
    let session = StoredValue::new(0u32);

    let picture = move || video.try_get_untracked().flatten().map(Picture::Video);

    let stop_recording = move || {
        recording_since.set(None);
        let Some(recorder) = recorder.try_update_value(Option::take).flatten() else {
            return;
        };
        spawn_local(async move {
            match recorder.finish().await {
                Ok(path) => toasts.info(format!("Saved {path}")),
                Err(error) => toasts.error(format!("The recording failed: {error}")),
            }
        });
    };

    let close = move || {
        session.update_value(|session| *session += 1);
        stop_recording();
        if let Some(stream) = stream.try_update_value(Option::take).flatten() {
            camera::close(&stream);
        }
        if let Some(video) = video.get_untracked() {
            video.set_src_object(None);
        }
        found.set(Found::default());
        speed.set(Speed::default());
        status.set(Status::Off);
    };

    let detect = move |this_session: u32| async move {
        let grabber = Grabber::new().map_err(ipc::describe)?;
        let mut last = js_sys::Date::now();
        loop {
            next_repaint().await;
            // The page may be gone after every wait, hence all the `try`s.
            if session.try_get_value() != Some(this_session) {
                return Ok::<(), String>(());
            }
            let Some(picture) = picture() else {
                return Ok(());
            };
            let look = settings.get_untracked();
            let frame = grabber
                .grab(&picture, look.input_size)
                .map_err(ipc::describe)?;
            let Some(frame) = frame else { continue };
            let report = ipc::detect(&frame, look).await?;
            if session.try_get_value() != Some(this_session) {
                return Ok(());
            }
            found.set(Found {
                width: frame.width as f32,
                height: frame.height as f32,
                detections: report.detections,
            });
            let now = js_sys::Date::now();
            let per_second = 1000.0 / (now - last).max(1.0);
            last = now;
            speed.update(|speed| {
                let first = speed.per_second == 0.0;
                let mix = |old: f64, new: f64| if first { new } else { old * 0.9 + new * 0.1 };
                speed.per_second = mix(speed.per_second, per_second);
                speed.milliseconds =
                    mix(speed.milliseconds.into(), report.milliseconds.into()) as f32;
            });
        }
    };

    let open = move |id: Option<String>| {
        close();
        problem.set(None);
        status.set(Status::Opening);
        let this_session = session.get_value();
        spawn_local(async move {
            let opened = camera::open(id.as_deref()).await;
            if session.try_get_value() != Some(this_session) {
                // Closed again while the camera was starting.
                if let Ok(stream) = opened {
                    camera::close(&stream);
                }
                return;
            }
            let opened = match opened {
                Ok(opened) => opened,
                Err(error) => {
                    status.set(Status::Off);
                    problem.set(Some(error));
                    return;
                }
            };
            let Some(video) = video.get_untracked() else {
                camera::close(&opened);
                return;
            };
            let unplugged = Closure::once_into_js(move || {
                if session.try_get_value() == Some(this_session) {
                    close();
                    problem.set(Some("The camera was disconnected.".into()));
                }
            });
            for track in camera::tracks(&opened) {
                track.set_onended(Some(unplugged.unchecked_ref()));
            }
            video.set_src_object(Some(&opened));
            // Starts by itself as well; this is for webviews that don't.
            let _ = video.play();
            chosen.set(camera::id_of(&opened));
            stream.set_value(Some(opened));
            status.set(Status::On);
            spawn_local(async move {
                let list = camera::list().await;
                cameras.try_set(list);
            });
            if let Err(error) = detect(this_session).await
                && session.try_get_value() == Some(this_session)
            {
                close();
                problem.set(Some(format!("Detection stopped: {error}")));
            }
        });
    };

    let leave_fullscreen = move || {
        if immersive.get_untracked() {
            immersive.set(false);
            spawn_local(async move {
                let _ = ipc::set_fullscreen(false).await;
            });
        }
    };
    let toggle_fullscreen = move || {
        if immersive.get_untracked() {
            return leave_fullscreen();
        }
        immersive.set(true);
        spawn_local(async move {
            if let Err(error) = ipc::set_fullscreen(true).await {
                toasts.error(error);
            }
        });
    };
    let close_camera = move || {
        leave_fullscreen();
        close();
    };

    let take_photo = move || {
        let Some(picture) = picture() else { return };
        let (found, look) = (found.get_untracked(), settings.get_untracked());
        spawn_local(async move {
            match recorder::save_photo(&picture, &found, look).await {
                Ok(path) => toasts.info(format!("Saved {path}")),
                Err(error) => toasts.error(error),
            }
        });
    };

    let toggle_recording = move || {
        if recording_since.get_untracked().is_some() {
            return stop_recording();
        }
        let Some(picture) = picture() else { return };
        recording_since.set(Some(js_sys::Date::now()));
        let this_session = session.get_value();
        spawn_local(async move {
            let current = move || Some((found.try_get_untracked()?, settings.try_get_untracked()?));
            match Recorder::start(picture, current).await {
                // Stopped again before it started: dropping it ends it.
                Ok(new) => {
                    let wanted = session.try_get_value() == Some(this_session)
                        && recording_since.try_get_untracked().flatten().is_some();
                    if wanted {
                        recorder.set_value(Some(new));
                    }
                }
                Err(error) => {
                    recording_since.try_set(None);
                    toasts.error(error);
                }
            }
        });
    };

    let keys = window_event_listener(leptos::ev::keydown, move |event| {
        let typing = event
            .target()
            .and_then(|target| target.dyn_into::<web_sys::Element>().ok())
            .is_some_and(|element| ["INPUT", "SELECT"].contains(&element.tag_name().as_str()));
        let modified = event.ctrl_key() || event.meta_key() || event.alt_key();
        if typing || modified || event.repeat() || status.get_untracked() != Status::On {
            return;
        }
        match event.key().as_str() {
            "f" => toggle_fullscreen(),
            "Escape" => leave_fullscreen(),
            "p" => take_photo(),
            "r" if recorder::is_supported() => toggle_recording(),
            "m" => settings.update(|s| s.mirrored = !s.mirrored),
            _ => {}
        }
    });

    on_cleanup(move || {
        keys.remove();
        // The signals of this page are going away, so only stop the devices.
        session.try_update_value(|session| *session += 1);
        drop(recorder.try_update_value(Option::take));
        if let Some(stream) = stream.try_update_value(Option::take).flatten() {
            camera::close(&stream);
        }
    });

    // Draws the boxes again whenever they, or how they should look, change.
    Effect::new(move |_| {
        let (found, look) = (found.get(), settings.get());
        let (Some(canvas), Some(video)) = (canvas.get(), video.get()) else {
            return;
        };
        // Without a size there is no camera, so there is nothing to draw on.
        let _ = overlay::draw(&canvas, &Picture::Video(video), &found, look);
    });

    let clock = RwSignal::new(js_sys::Date::now());
    let ticking = set_interval_with_handle(
        move || clock.set(js_sys::Date::now()),
        std::time::Duration::from_millis(500),
    );
    on_cleanup(move || {
        if let Ok(ticking) = ticking {
            ticking.clear();
        }
    });
    let recorded = move || {
        let since = recording_since.get()?;
        let seconds = ((clock.get() - since) / 1000.0).max(0.0) as u32;
        Some(format!("{:02}:{:02}", seconds / 60, seconds % 60))
    };

    let is_on = move || status.get() == Status::On;
    view! {
        <div class="flex h-full">
            <div class=move || if immersive.get() { "min-w-0 flex-1" } else { "min-w-0 flex-1 p-4" }>
                <div class=move || {
                    let shape = if immersive.get() { "" } else { "rounded-card" };
                    let color = if is_on() { "bg-black" } else { "bg-surface" };
                    format!("group/stage relative h-full overflow-hidden {shape} {color}")
                }>
                    <video
                        node_ref=video
                        autoplay
                        playsinline
                        prop:muted=true
                        class=move || {
                            let shown = if is_on() { "" } else { "hidden" };
                            let mirror = if settings.get().mirrored { "-scale-x-100" } else { "" };
                            format!("absolute inset-0 h-full w-full object-contain {shown} {mirror}")
                        }
                    ></video>
                    <canvas
                        node_ref=canvas
                        class="pointer-events-none absolute inset-0 h-full w-full object-contain"
                        class:hidden=move || !is_on()
                    ></canvas>

                    <Show when=move || !is_on()>
                        <Welcome
                            opening=Signal::derive(move || status.get() == Status::Opening)
                            problem
                            on_open=Callback::new(move |()| open(chosen.get_untracked()))
                        />
                    </Show>

                    <Show when=is_on>
                        <div class="absolute top-4 left-4 flex gap-2 text-xs font-medium">
                            <span class="flex items-center gap-2 rounded-pill bg-black/60 px-3 py-1.5 backdrop-blur-md">
                                <span class="animate-pulse-dot h-2 w-2 rounded-full bg-success"></span>
                                "Live"
                                <span class="tabular-nums text-muted">
                                    {move || format!("{:.0} fps", speed.get().per_second)}
                                </span>
                            </span>
                            {move || recorded().map(|time| view! {
                                <span class="flex items-center gap-2 rounded-pill bg-danger px-3 py-1.5 tabular-nums text-white">
                                    <span class="animate-pulse-dot h-2 w-2 rounded-full bg-white"></span>
                                    {time}
                                </span>
                            })}
                        </div>

                        <div class="absolute inset-x-0 bottom-4 flex justify-center px-4">
                            <div class=move || {
                                // Out of the way in fullscreen, until the mouse moves over.
                                let fade = if immersive.get() {
                                    "opacity-0 transition-opacity duration-200 hover:opacity-100 focus-within:opacity-100"
                                } else {
                                    ""
                                };
                                format!("flex max-w-full items-center gap-1 rounded-pill bg-black/60 p-1.5 ring-1 ring-white/10 backdrop-blur-md {fade}")
                            }>
                                <IconButton
                                    icon="power"
                                    label="Close camera"
                                    on_click=Callback::new(move |()| close_camera())
                                />
                                <Show when=move || { cameras.get().len() > 1 }>
                                    <select
                                        aria-label="Camera"
                                        class="h-10 min-w-0 max-w-48 cursor-pointer appearance-none truncate rounded-pill bg-transparent px-3 text-sm text-text transition-colors duration-150 hover:bg-white/10"
                                        on:change=move |event| open(Some(event_target_value(&event)))
                                    >
                                        {move || cameras.get().into_iter().map(|camera| {
                                            let id = camera.id.clone();
                                            view! {
                                                <option
                                                    class="bg-surface"
                                                    value=camera.id
                                                    selected=move || chosen.get().as_ref() == Some(&id)
                                                >{camera.name}</option>
                                            }
                                        }).collect_view()}
                                    </select>
                                </Show>
                                <IconButton
                                    icon="flip"
                                    label="Mirror (M)"
                                    active=Signal::derive(move || settings.get().mirrored)
                                    on_click=Callback::new(move |()| settings.update(|s| s.mirrored = !s.mirrored))
                                />
                                <button
                                    title="Take photo (P)"
                                    aria-label="Take photo"
                                    class="mx-1 grid h-11 w-11 shrink-0 place-items-center rounded-full bg-white text-bg transition-transform duration-150 hover:scale-105 active:scale-95"
                                    on:click=move |_| take_photo()
                                >
                                    <Icon name="camera"/>
                                </button>
                                <Show when=recorder::is_supported>
                                    <button
                                        title="Record (R)"
                                        aria-label=move || if recording_since.get().is_some() { "Stop recording" } else { "Record" }
                                        class="grid h-10 w-10 shrink-0 place-items-center rounded-full text-danger transition-colors duration-150 hover:bg-white/10"
                                        on:click=move |_| toggle_recording()
                                    >
                                        {move || {
                                            let name = if recording_since.get().is_some() { "stop" } else { "record" };
                                            view! { <Icon name/> }
                                        }}
                                    </button>
                                </Show>
                                <IconButton
                                    icon=Signal::derive(move || if immersive.get() { "minimize" } else { "fullscreen" })
                                    label=Signal::derive(move || if immersive.get() { "Leave fullscreen (F)" } else { "Fullscreen (F)" })
                                    on_click=Callback::new(move |()| toggle_fullscreen())
                                />
                            </div>
                        </div>
                    </Show>
                </div>
            </div>
            <Show when=move || !immersive.get()>
                <Panel found>
                    <div>
                        <div class="mb-2 flex items-center justify-between text-sm">
                            "Detail"
                            <span class="text-xs tabular-nums text-faint">
                                {move || is_on().then(|| format!("{:.0} ms", speed.get().milliseconds))}
                            </span>
                        </div>
                        <Segments
                            options=vec![(320, "Fast"), (480, "Balanced"), (640, "Sharp")]
                            value=Signal::derive(move || settings.get().input_size)
                            on_change=Callback::new(move |size| settings.update(|s| s.input_size = size))
                        />
                    </div>
                    <Toggle
                        label="Show certainty"
                        value=Signal::derive(move || settings.get().show_confidence)
                        on_change=Callback::new(move |on| settings.update(|s| s.show_confidence = on))
                    />
                </Panel>
            </Show>
        </div>
    }
}

/// What is shown while the camera is closed.
#[component]
fn Welcome(
    opening: Signal<bool>,
    problem: RwSignal<Option<String>>,
    on_open: Callback<()>,
) -> impl IntoView {
    view! {
        <div class="animate-fade-in flex h-full flex-col items-center justify-center p-8 text-center">
            <img src="/mark.svg" alt="" class="mb-6 h-20 w-20" draggable="false"/>
            <h1 class="text-2xl font-semibold tracking-tight">"See what your camera sees"</h1>
            <p class="mt-2 max-w-sm text-sm leading-relaxed text-muted">
                "boxcam recognises 80 kinds of things, from people and pets to cups and keyboards."
            </p>
            <button
                class=format!("{BUTTON_PRIMARY} mt-6")
                disabled=opening
                on:click=move |_| on_open.run(())
            >
                {move || if opening.get() {
                    view! { <Spinner class="h-4 w-4"/> "Opening…" }.into_any()
                } else {
                    view! { <Icon name="camera" class="h-4 w-4"/> "Open camera" }.into_any()
                }}
            </button>
            {move || problem.get().map(|problem| view! {
                <p class="animate-fade-in mt-5 max-w-md rounded-xl bg-danger/15 px-4 py-3 text-sm text-[#ffd1d3]" role="alert">{problem}</p>
            })}
            <p class="mt-6 flex items-center gap-1.5 text-xs text-faint">
                <Icon name="lock" class="h-3.5 w-3.5"/>
                "The footage never leaves this computer."
            </p>
        </div>
    }
}
