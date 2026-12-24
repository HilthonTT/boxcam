use std::time::Duration;

use leptos::html::{Canvas, Video};
use leptos::prelude::*;
use leptos::task::spawn_local;
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::Closure;
use web_sys::MediaStream;

use crate::app::Shared;
use crate::components::deck::{Deck, LastCapture};
use crate::components::icons::Icon;
use crate::components::sheet::CameraChoice;
use crate::components::toasts::toasts;
use crate::components::ui::{BUTTON_PRIMARY, IconButton, Spinner, Viewfinder};
use crate::ipc;
use crate::media::camera::{self, Camera};
use crate::media::frame::Grabber;
use crate::media::overlay::{self, Scene};
use crate::media::recorder::{self, Recorder};
use crate::media::tracks::{BENEFIT_OF_DOUBT, Group, Tracks};
use crate::media::{Picture, next_repaint};
use crate::settings::{Values, settings};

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
    let Shared {
        camera_wanted,
        fullscreen,
        capture,
        ..
    } = Shared::get();

    let status = RwSignal::new(Status::Off);
    let problem = RwSignal::new(None::<String>);
    let cameras = RwSignal::new(Vec::<Camera>::new());
    let chosen = RwSignal::new(None::<String>);
    let groups = RwSignal::new(Vec::<Group>::new());
    let only = RwSignal::new(None::<usize>);
    let speed = RwSignal::new(0.0);
    let recording = RwSignal::new(Recording::Off);
    let flashes = RwSignal::new(0u32);
    let video = NodeRef::<Video>::new();
    let canvas = NodeRef::<Canvas>::new();
    let stream = StoredValue::new_local(None::<MediaStream>);
    let recorder = StoredValue::new_local(None::<Recorder>);
    let tracks = StoredValue::new(Tracks::default());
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

    let close = move || {
        session.update_value(|session| *session += 1);
        stop_recording();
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
            // Objects that are already there may be less certain than new ones.
            let wanted = Values {
                min_confidence: look.min_confidence * BENEFIT_OF_DOUBT,
                ..look
            };
            let report = ipc::detect(&frame, wanted).await?;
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
            // Only tell the page when something really changed.
            let new = tracks.with_value(Tracks::groups);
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
        camera_wanted.set(true);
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
            spawn_local(animate(this_session));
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
        camera_wanted.set(false);
        leave_fullscreen();
        close();
    };

    let take_photo = move || {
        let (Some(picture), Some(scene)) = (picture(), scene()) else {
            return;
        };
        flashes.update(|flashes| *flashes += 1);
        spawn_local(async move {
            match recorder::save_photo(&picture, &scene).await {
                Ok(new) => capture.set(Some(new)),
                Err(error) => toasts.error(error),
            }
        });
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
            .is_some_and(|element| element.tag_name() == "SELECT");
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

    // Coming back from another page.
    if camera_wanted.get_untracked() {
        Effect::new(move |_| open(chosen.get_untracked()));
    }

    let is_on = move || status.get() == Status::On;
    let nothing = Signal::derive(move || {
        if is_on() {
            "Nothing recognised"
        } else {
            "Camera off"
        }
    });
    let choice = CameraChoice {
        cameras,
        chosen,
        choose: Callback::new(move |id| open(Some(id))),
        speed: speed.into(),
    };
    view! {
        <div
            class="relative flex h-full flex-col"
            class:cursor-none=asleep
            on:mousemove=move |_| if fullscreen.get_untracked() { wake() }
        >
            <div class="relative min-h-0 flex-1 overflow-hidden">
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
                        on_open=Callback::new(move |()| open(chosen.get_untracked()))
                    />
                </Show>
                // The timer is hidden then, but a recording should never go unnoticed.
                <Show when=move || asleep.get() && recorded().is_some()>
                    <span class="absolute top-5 right-5 h-3 w-3 rounded-full bg-record"></span>
                </Show>
            </div>
            <Deck
                groups
                only
                nothing
                camera=choice
                asleep
                actions=move || view! {
                    <Show when=is_on>
                        <IconButton
                            icon="power"
                            label="Turn off the camera"
                            on_click=Callback::new(move |()| close_camera())
                        />
                        <IconButton
                            icon=Signal::derive(move || if fullscreen.get() { "minimize" } else { "fullscreen" })
                            label=Signal::derive(move || if fullscreen.get() { "Leave fullscreen (F)" } else { "Fullscreen (F)" })
                            on_click=Callback::new(move |()| toggle_fullscreen())
                        />
                    </Show>
                }
            >
                <Show when=is_on>
                    <span class="w-12 text-right text-sm font-semibold tabular-nums text-record">{recorded}</span>
                    <Show when=recorder::is_supported fallback=|| view! { <div class="w-12"></div> }>
                        <RecordButton recording on_click=Callback::new(move |()| toggle_recording())/>
                    </Show>
                    <button
                        title="Take a photo (P)"
                        aria-label="Take a photo"
                        class="group grid h-[72px] w-[72px] place-items-center rounded-full border-[3px] border-ink"
                        on:click=move |_| take_photo()
                    >
                        <span class="h-14 w-14 rounded-full bg-ink transition-transform duration-150 group-hover:scale-95 group-active:scale-85"></span>
                    </button>
                    <LastCapture/>
                    <span class="w-12"></span>
                </Show>
            </Deck>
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
            class="grid h-12 w-12 place-items-center rounded-full border-[3px] border-line transition-colors duration-150 hover:border-soft"
            on:click=move |_| on_click.run(())
        >
            {move || if recording.get() == Recording::Saving {
                view! { <Spinner class="h-5 w-5"/> }.into_any()
            } else {
                view! {
                    <span class=move || {
                        let shape = if matches!(recording.get(), Recording::On(_)) { "h-4 w-4 rounded-[4px]" } else { "h-7 w-7 rounded-[14px]" };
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
        <Viewfinder closing=opening>
            <img src="/mark.svg" alt="" class="mb-6 h-20 w-20"/>
            <h1 class="wide text-5xl font-bold tracking-tight">"Point it at something"</h1>
            <p class="mt-4 max-w-md leading-relaxed text-soft">
                "boxcam names what your camera sees. It knows 80 kinds of things, from people and pets to cups and keyboards."
            </p>
            <button
                class=format!("{BUTTON_PRIMARY} mt-7")
                disabled=opening
                on:click=move |_| on_open.run(())
            >
                {move || if opening.get() {
                    view! { <Spinner class="h-4 w-4"/> "Opening…" }.into_any()
                } else {
                    view! { <Icon name="camera" class="h-4 w-4"/> "Open camera" }.into_any()
                }}
            </button>
            {move || match problem.get() {
                Some(problem) => view! {
                    <p class="rise mt-6 max-w-md rounded-control border-l-4 border-record bg-raised px-4 py-3 text-left text-sm" role="alert">{problem}</p>
                }.into_any(),
                None => view! {
                    <p class="mt-6 flex items-center gap-1.5 text-[13px] text-soft">
                        <Icon name="lock" class="h-3.5 w-3.5"/>
                        "The footage never leaves this computer."
                    </p>
                }.into_any(),
            }}
        </Viewfinder>
    }
}
