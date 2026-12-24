use std::time::Duration;

use boxcam_core::messages::Sighting;
use leptos::html::Canvas;
use leptos::prelude::*;
use leptos::task::spawn_local;
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::Closure;
use web_sys::MediaStream;

use crate::alerts::Alerts;
use crate::app::{Page, Shared};
use crate::components::icons::Icon;
use crate::components::side::{Activity, InView};
use crate::components::toasts::toasts;
use crate::components::ui::{BUTTON_PRIMARY, IconButton, Spinner};
use crate::media::camera;
use crate::media::frame::Grabber;
use crate::media::overlay::{self, Scene};
use crate::media::recorder::{self, Recorder};
use crate::media::tracks::{BENEFIT_OF_DOUBT, Group, Tracks};
use crate::media::watcher::{News, Watcher};
use crate::media::{Picture, next_repaint};
use crate::settings::settings;
use crate::{ipc, time};

/// How many sightings to list next to the camera.
const MOST_ACTIVITY: usize = 50;
/// How long the controls stay in fullscreen after the mouse stops.
const AWAKE: Duration = Duration::from_millis(2500);

#[derive(Clone, Copy, PartialEq)]
enum Status {
    Off,
    Opening,
    On,
}

/// There is one file at a time, so the next recording has to wait until the
/// last one is saved.
#[derive(Clone, Copy, PartialEq)]
enum Recording {
    Off,
    Starting,
    /// Since this moment.
    On(f64),
    Saving,
}

/// Shows the camera, with a box around everything it recognises.
#[component]
pub fn LivePage() -> impl IntoView {
    let toasts = toasts();
    let settings = settings();
    let alerts = Alerts::get();
    let shared = Shared::get();
    let Shared {
        fullscreen,
        capture,
        speed,
        video,
        ..
    } = shared;

    let status = RwSignal::new(Status::Off);
    let problem = RwSignal::new(None::<String>);
    let groups = RwSignal::new(Vec::<Group>::new());
    let only = RwSignal::new(None::<usize>);
    let activity = RwSignal::new(Vec::<Sighting>::new());
    let recording = RwSignal::new(Recording::Off);
    let flashes = RwSignal::new(0u32);
    let canvas = NodeRef::<Canvas>::new();
    let stream = StoredValue::new_local(None::<MediaStream>);
    let recorder = StoredValue::new_local(None::<Recorder>);
    let tracks = StoredValue::new(Tracks::default());
    let watcher = StoredValue::new(Watcher::default());
    // Whether the boxes have to be drawn again, even if none of them moved.
    let outdated = StoredValue::new(true);
    // Goes up whenever the camera opens or closes, so that work which was
    // started for an earlier one knows that it should stop.
    let session = StoredValue::new(0u32);

    let picture = move || video.try_get_untracked().flatten().map(Picture::Video);

    // Nothing once the page is gone.
    let scene = move || {
        Some(Scene {
            tracks: tracks.try_with_value(|tracks| tracks.all().to_vec())?,
            only: only.try_get_untracked()?,
            look: settings.try_get_untracked()?,
        })
    };

    let stop_recording = move || {
        let Some(recorder) = recorder.try_update_value(Option::take).flatten() else {
            return;
        };
        recording.set(Recording::Saving);
        spawn_local(async move {
            match recorder.finish().await {
                Ok(new) => capture.set(Some(new)),
                Err(error) => toasts.error(format!("The recording failed: {error}")),
            }
            recording.try_set(Recording::Off);
        });
    };

    // Without a flash, for alerts.
    let save_photo = move || {
        let (Some(picture), Some(scene)) = (picture(), scene()) else {
            return;
        };
        spawn_local(async move {
            match recorder::save_photo(&picture, &scene).await {
                Ok(new) => capture.set(Some(new)),
                Err(error) => toasts.error(error),
            }
        });
    };

    let remember = move |news: News| {
        let is_new = matches!(news, News::Appeared(_));
        let (News::Appeared(sighting) | News::WentOn(sighting)) = news;
        if is_new {
            activity.update(|activity| {
                activity.push(sighting);
                if activity.len() > MOST_ACTIVITY {
                    activity.remove(0);
                }
            });
        }
        if !settings.get_untracked().remember {
            return;
        }
        let looks = picture().zip(scene()).filter(|_| is_new);
        spawn_local(async move {
            let written = async {
                let Some((picture, scene)) = looks else {
                    return ipc::update_sighting(&sighting).await;
                };
                // Only with the box that it is about.
                let scene = Scene {
                    only: Some(sighting.class),
                    ..scene
                };
                let picture = recorder::snapshot(&picture, &scene).await?;
                ipc::add_sighting(&sighting, picture).await
            };
            match written.await {
                Ok(()) => shared.history.update(|version| *version += 1),
                Err(error) => toasts.error(format!("The history isn't saved: {error}")),
            }
        });
    };

    let close = move || {
        session.update_value(|session| *session += 1);
        stop_recording();
        let news = watcher.try_update_value(Watcher::finish);
        news.into_iter().flatten().for_each(remember);
        alerts.reset();
        if let Some(stream) = stream.try_update_value(Option::take).flatten() {
            camera::close(&stream);
        }
        if let Some(video) = video.get_untracked() {
            video.set_src_object(None);
        }
        tracks.set_value(Tracks::default());
        groups.set(Vec::new());
        only.set(None);
        speed.set(0.0);
        status.set(Status::Off);
        shared.live.set(false);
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
            let report = ipc::detect(
                &frame,
                shared.network(look.network),
                look.input_size,
                look.min_confidence * BENEFIT_OF_DOUBT,
            )
            .await?;
            if session.try_get_value() != Some(this_session) {
                return Ok(());
            }
            tracks.update_value(|tracks| {
                tracks.update(
                    &report.detections,
                    frame.width as f32,
                    frame.height as f32,
                    look.min_confidence,
                );
            });
            outdated.set_value(true);
            let new = tracks.with_value(Tracks::groups);
            let news = watcher.try_update_value(|watcher| watcher.update(&new, time::now()));
            news.into_iter().flatten().for_each(remember);
            if tracks.with_value(|tracks| alerts.look(tracks, toasts)) {
                save_photo();
            }
            // Only tell the page when something really changed.
            if groups.with_untracked(|old| *old != new) {
                groups.set(new);
            }
            let now = js_sys::Date::now();
            let per_second = 1000.0 / (now - last).max(1.0);
            last = now;
            speed.update(|speed| {
                *speed = if *speed == 0.0 {
                    per_second
                } else {
                    *speed * 0.9 + per_second * 0.1
                };
            });
        }
    };

    // Draws the boxes, more often than there are detections, so they glide.
    let animate = move |this_session: u32| async move {
        let mut last = js_sys::Date::now();
        let mut room = (0, 0);
        loop {
            next_repaint().await;
            if session.try_get_value() != Some(this_session) {
                return;
            }
            let (Some(canvas), Some(picture), Some(scene)) =
                (canvas.try_get_untracked().flatten(), picture(), scene())
            else {
                return;
            };
            let now = js_sys::Date::now();
            let moved = tracks.try_update_value(|tracks| tracks.step((now - last) as f32));
            last = now;
            let new_room = (canvas.client_width(), canvas.client_height());
            if moved == Some(true) || outdated.get_value() || new_room != room {
                room = new_room;
                outdated.set_value(false);
                // Without a size there is no picture yet, so nothing to draw on.
                let _ = overlay::draw(&canvas, &picture, &scene);
            }
        }
    };
    Effect::new(move |_| {
        settings.track();
        only.track();
        outdated.set_value(true);
    });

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
            shared.camera.set(camera::id_of(&opened));
            stream.set_value(Some(opened));
            status.set(Status::On);
            shared.live.set(true);
            spawn_local(animate(this_session));
            spawn_local(async move {
                let list = camera::list().await;
                shared.cameras.set(list);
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
        if fullscreen.get_untracked() {
            fullscreen.set(false);
            spawn_local(async move {
                let _ = ipc::set_fullscreen(false).await;
            });
        }
    };
    let toggle_fullscreen = move || {
        if fullscreen.get_untracked() {
            return leave_fullscreen();
        }
        fullscreen.set(true);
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
        flashes.update(|flashes| *flashes += 1);
        save_photo();
    };

    let toggle_recording = move || {
        match recording.get_untracked() {
            Recording::Off => {}
            Recording::On(_) => return stop_recording(),
            Recording::Starting | Recording::Saving => return,
        }
        let Some(picture) = picture() else { return };
        recording.set(Recording::Starting);
        let this_session = session.get_value();
        spawn_local(async move {
            match Recorder::start(picture, scene).await {
                Ok(new) if session.try_get_value() == Some(this_session) => {
                    recorder.set_value(Some(new));
                    recording.set(Recording::On(js_sys::Date::now()));
                }
                // The camera was closed in the meantime.
                Ok(new) => {
                    let _ = new.finish().await;
                    recording.try_set(Recording::Off);
                }
                Err(error) => {
                    recording.try_set(Recording::Off);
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
        let elsewhere = shared.page.get_untracked() != Page::Live || shared.palette.get_untracked();
        let off = status.get_untracked() != Status::On;
        if typing || modified || elsewhere || off || event.repeat() {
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

    let clock = RwSignal::new(js_sys::Date::now());
    let ticking = set_interval_with_handle(
        move || clock.set(js_sys::Date::now()),
        Duration::from_millis(500),
    );
    on_cleanup(move || {
        if let Ok(ticking) = ticking {
            ticking.clear();
        }
    });
    let recorded = move || {
        let Recording::On(since) = recording.get() else {
            return None;
        };
        let seconds = ((clock.get() - since) / 1000.0).max(0.0) as u32;
        Some(format!("{:02}:{:02}", seconds / 60, seconds % 60))
    };

    // In fullscreen, the controls go away until the mouse moves.
    let awake = RwSignal::new(true);
    let sleep = StoredValue::new(None::<TimeoutHandle>);
    let wake = move || {
        if let Some(old) = sleep.try_update_value(Option::take).flatten() {
            old.clear();
        }
        if !awake.get_untracked() {
            awake.set(true);
        }
        let new = set_timeout_with_handle(
            move || {
                awake.try_set(false);
            },
            AWAKE,
        );
        sleep.set_value(new.ok());
    };
    Effect::new(move |_| {
        if fullscreen.get() {
            wake();
        }
    });
    let asleep = Signal::derive(move || fullscreen.get() && !awake.get());

    // Another camera was chosen in the settings.
    Effect::new(move |_| {
        let wanted = shared.camera.get();
        let used = stream.with_value(|stream| stream.as_ref().and_then(camera::id_of));
        if used.is_some() && wanted.is_some() && used != wanted {
            open(wanted);
        }
    });

    let is_on = move || status.get() == Status::On;
    let nothing = Signal::derive(move || {
        if is_on() {
            "Nothing recognised"
        } else {
            "The camera is off"
        }
    });
    view! {
        <div
            class=move || {
                let place = if fullscreen.get() { "" } else { "gap-4 p-4" };
                format!("absolute inset-0 flex {place}")
            }
            // Keeps its size, unlike when it isn't displayed at all.
            class:invisible=move || shared.page.get() != Page::Live
            class:cursor-none=asleep
            on:mousemove=move |_| if fullscreen.get_untracked() { wake() }
        >
            <div class=move || {
                let shape = if fullscreen.get() { "" } else { "rounded-card" };
                let color = if is_on() { "bg-black" } else { "bg-surface" };
                format!("relative min-w-0 flex-1 overflow-hidden {shape} {color}")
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
                {move || (flashes.get() > 0).then(|| view! {
                    <div class="flash pointer-events-none absolute inset-0 bg-white"></div>
                })}
                <Show when=move || !is_on()>
                    <Welcome
                        opening=Signal::derive(move || status.get() == Status::Opening)
                        problem
                        on_open=Callback::new(move |()| open(shared.camera.get_untracked()))
                    />
                </Show>
                // Always there, because a recording should never go unnoticed.
                {move || recorded().map(|time| view! {
                    <span class="absolute top-4 left-4 flex h-8 items-center gap-2 rounded-full bg-record px-3.5 text-sm font-semibold tabular-nums text-bg">
                        <span class="h-2 w-2 rounded-full bg-bg"></span>
                        {time}
                    </span>
                })}
                <Show when=is_on>
                    <div class=move || {
                        let hidden = if asleep.get() { "translate-y-24 opacity-0" } else { "" };
                        format!("absolute inset-x-0 bottom-5 flex justify-center transition duration-300 {hidden}")
                    }>
                        <div class="flex items-center gap-2 rounded-full bg-bg/80 p-2 ring-1 ring-white/10 backdrop-blur-xl">
                            <IconButton
                                icon="power"
                                label="Turn off the camera"
                                on_click=Callback::new(move |()| close_camera())
                            />
                            <IconButton
                                icon="flip"
                                label="Mirror (M)"
                                active=Signal::derive(move || settings.get().mirrored)
                                on_click=Callback::new(move |()| settings.update(|s| s.mirrored = !s.mirrored))
                            />
                            <button
                                title="Take a photo (P)"
                                aria-label="Take a photo"
                                class="group mx-1 grid h-14 w-14 place-items-center rounded-full border-[3px] border-ink"
                                on:click=move |_| take_photo()
                            >
                                <span class="h-10 w-10 rounded-full bg-ink transition-transform duration-150 group-hover:scale-95 group-active:scale-85"></span>
                            </button>
                            <Show when=recorder::is_supported>
                                <RecordButton recording on_click=Callback::new(move |()| toggle_recording())/>
                            </Show>
                            <IconButton
                                icon=Signal::derive(move || if fullscreen.get() { "minimize" } else { "fullscreen" })
                                label=Signal::derive(move || if fullscreen.get() { "Leave fullscreen (F)" } else { "Fullscreen (F)" })
                                on_click=Callback::new(move |()| toggle_fullscreen())
                            />
                            {move || capture.get().map(|preview| view! {
                                <button
                                    title="Saved. Show the gallery"
                                    aria-label="Saved. Show the gallery"
                                    class="rise h-10 w-10 overflow-hidden rounded-full ring-2 ring-white/20 transition-shadow duration-150 hover:ring-ink"
                                    on:click=move |_| {
                                        leave_fullscreen();
                                        shared.page.set(Page::Gallery);
                                    }
                                >
                                    <img src=preview alt="" class="h-full w-full object-cover"/>
                                </button>
                            })}
                        </div>
                    </div>
                </Show>
            </div>
            <Show when=move || !fullscreen.get()>
                <aside class="flex w-72 shrink-0 flex-col gap-4">
                    <InView groups only nothing/>
                    <Activity sightings=activity/>
                </aside>
            </Show>
        </div>
    }
}

#[component]
fn RecordButton(recording: RwSignal<Recording>, on_click: Callback<()>) -> impl IntoView {
    let label = move || match recording.get() {
        Recording::On(_) => "Stop recording (R)",
        Recording::Saving => "Saving the recording",
        Recording::Off | Recording::Starting => "Record (R)",
    };
    view! {
        <button
            title=label
            aria-label=label
            disabled=move || matches!(recording.get(), Recording::Starting | Recording::Saving)
            class="grid h-10 w-10 place-items-center rounded-full transition-colors duration-150 hover:bg-white/10"
            on:click=move |_| on_click.run(())
        >
            {move || if recording.get() == Recording::Saving {
                view! { <Spinner class="h-5 w-5"/> }.into_any()
            } else {
                view! {
                    <span class=move || {
                        let shape = if matches!(recording.get(), Recording::On(_)) { "h-4 w-4 rounded-[4px]" } else { "h-5 w-5 rounded-[10px]" };
                        format!("bg-record transition-all duration-200 {shape}")
                    }></span>
                }.into_any()
            }}
        </button>
    }
}

/// Shown while the camera is off.
#[component]
fn Welcome(
    opening: Signal<bool>,
    problem: RwSignal<Option<String>>,
    on_open: Callback<()>,
) -> impl IntoView {
    view! {
        <div class="flex h-full flex-col items-center justify-center p-10 text-center">
            <img src="/mark.svg" alt="" class="mb-7 h-20 w-20" draggable="false"/>
            <h1 class="text-4xl font-bold tracking-tight">"See what your camera sees"</h1>
            <p class="mt-3 max-w-md leading-relaxed text-soft">
                "boxcam recognises 80 kinds of things, from people and pets to cups and keyboards."
            </p>
            <button
                class=format!("{BUTTON_PRIMARY} mt-8 !h-12 !px-7 !text-[15px]")
                disabled=opening
                on:click=move |_| on_open.run(())
            >
                {move || if opening.get() {
                    view! { <Spinner class="h-4 w-4"/> "Turning on…" }.into_any()
                } else {
                    "Turn on camera".into_any()
                }}
            </button>
            {move || match problem.get() {
                Some(problem) => view! {
                    <p class="rise mt-6 max-w-md rounded-2xl bg-raised px-5 py-3.5 text-sm ring-1 ring-record/50" role="alert">{problem}</p>
                }.into_any(),
                None => view! {
                    <p class="mt-6 flex items-center gap-1.5 text-[13px] text-soft">
                        <Icon name="lock" class="h-3.5 w-3.5"/>
                        "The footage never leaves this computer."
                    </p>
                }.into_any(),
            }}
        </div>
    }
}
