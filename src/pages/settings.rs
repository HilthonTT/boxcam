use boxcam_core::messages::Network;
use leptos::prelude::*;
use leptos::task::spawn_local;

use crate::app::Shared;
use crate::components::toasts::toasts;
use crate::components::ui::{BUTTON, PageFrame, Segments, Slider, Toggle};
use crate::ipc;
use crate::media::recorder;
use crate::settings::settings;

#[component]
pub fn SettingsPage() -> impl IntoView {
    let shared = Shared::get();
    let settings = settings();
    let networks = move || {
        let networks = shared.networks.get().into_iter();
        networks
            .map(|network| (network, network.name()))
            .collect::<Vec<_>>()
    };
    view! {
        <PageFrame title="Settings">
            <div class="grid grid-cols-2 items-start gap-4">
                <Card title="Detection">
                    <Choice
                        label="Network"
                        text="A bigger one makes fewer mistakes, but is slower. Photos always use the biggest."
                    >
                        <Show
                            when=move || { shared.networks.with(Vec::len) > 1 }
                            fallback=move || view! {
                                <p class="text-sm text-soft">
                                    {move || networks().first().map(|(_, name)| *name)}
                                    " is the only one installed. See docs/models.md for how to add more."
                                </p>
                            }
                        >
                            <Segments
                                options=networks()
                                value=Signal::derive(move || {
                                    let wanted: Network = settings.get().network;
                                    shared.network(wanted)
                                })
                                on_change=Callback::new(move |network| settings.update(|s| s.network = network))
                            />
                        </Show>
                    </Choice>
                    <Choice label="Detail" text="More detail finds smaller objects, but is slower.">
                        <Segments
                            options=vec![(320, "Low"), (480, "Medium"), (640, "High")]
                            value=Signal::derive(move || settings.get().input_size)
                            on_change=Callback::new(move |size| settings.update(|s| s.input_size = size))
                        />
                        <Show when=move || { shared.speed.get() > 0.0 }>
                            <p class="mt-2 text-[13px] tabular-nums text-soft">
                                {move || format!("Now looking {:.0} times per second.", shared.speed.get())}
                            </p>
                        </Show>
                    </Choice>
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
                </Card>
                <div class="flex flex-col gap-4">
                    <Card title="Camera">
                        <Show
                            when=move || { !shared.cameras.with(Vec::is_empty) }
                            fallback=|| view! {
                                <p class="text-sm text-soft">"Turn on the camera once to choose between your cameras."</p>
                            }
                        >
                            <select
                                aria-label="Camera"
                                class="h-10 w-full cursor-pointer appearance-none truncate rounded-full bg-raised px-4 text-sm text-ink"
                                on:change=move |event| shared.camera.set(Some(event_target_value(&event)))
                            >
                                {move || shared.cameras.get().into_iter().map(|camera| {
                                    let id = camera.id.clone();
                                    view! {
                                        <option
                                            value=camera.id
                                            selected=move || shared.camera.get().as_ref() == Some(&id)
                                        >{camera.name}</option>
                                    }
                                }).collect_view()}
                            </select>
                        </Show>
                        <Toggle
                            label="Mirror the camera"
                            value=Signal::derive(move || settings.get().mirrored)
                            on_change=Callback::new(move |on| settings.update(|s| s.mirrored = on))
                        />
                    </Card>
                    <HistoryCard/>
                    <Card title="Shortcuts">
                        <Shortcuts/>
                    </Card>
                </div>
            </div>
        </PageFrame>
    }
}

#[component]
fn Card(title: &'static str, children: Children) -> impl IntoView {
    view! {
        <section class="flex flex-col gap-5 rounded-card bg-surface p-6">
            <h2 class="font-semibold">{title}</h2>
            {children()}
        </section>
    }
}

#[component]
fn Choice(label: &'static str, text: &'static str, children: Children) -> impl IntoView {
    view! {
        <div>
            <p class="text-sm">{label}</p>
            <p class="mt-0.5 mb-3 text-[13px] leading-relaxed text-soft">{text}</p>
            {children()}
        </div>
    }
}

#[component]
fn HistoryCard() -> impl IntoView {
    let shared = Shared::get();
    let settings = settings();
    let toasts = toasts();
    // Deleting takes a second click.
    let sure = RwSignal::new(false);
    let forget = move |keep_days: u32| {
        spawn_local(async move {
            if let Err(error) = ipc::forget_history(keep_days).await {
                toasts.error(error);
            }
            shared.history.update(|version| *version += 1);
        });
    };
    view! {
        <Card title="History">
            <Toggle
                label="Remember what the camera sees"
                value=Signal::derive(move || settings.get().remember)
                on_change=Callback::new(move |on| settings.update(|s| s.remember = on))
            />
            <Choice label="Keep it for" text="Older days are deleted, with their pictures.">
                <Segments
                    options=vec![(7, "7 days"), (30, "30 days"), (0, "Always")]
                    value=Signal::derive(move || settings.get().keep_days)
                    on_change=Callback::new(move |days| {
                        // Takes effect at the next start, so there is time to
                        // change your mind.
                        settings.update(|s| s.keep_days = days);
                    })
                />
            </Choice>
            <div class="flex items-center justify-between gap-4" on:mouseleave=move |_| sure.set(false)>
                <p class="text-[13px] leading-relaxed text-soft">"Everything stays on this computer."</p>
                <button
                    class=move || if sure.get() { format!("{BUTTON} !bg-record !text-bg") } else { BUTTON.into() }
                    on:click=move |_| {
                        if sure.get_untracked() {
                            forget(0);
                        }
                        sure.update(|sure| *sure = !*sure);
                    }
                >{move || if sure.get() { "Delete everything?" } else { "Delete history" }}</button>
            </div>
        </Card>
    }
}

#[component]
fn Shortcuts() -> impl IntoView {
    let record = recorder::is_supported().then_some(("R", "Start or stop recording"));
    let keys = [
        ("P", "Take a photo"),
        ("M", "Mirror the camera"),
        ("F", "Fullscreen"),
        ("Ctrl K", "Search"),
    ];
    view! {
        <ul class="flex flex-col gap-2.5 text-sm">
            {keys
                .into_iter()
                .chain(record)
                .map(|(key, action)| view! {
                    <li class="flex items-center justify-between">
                        {action}
                        <kbd class="rounded-lg bg-raised px-2.5 py-1 font-sans text-xs font-semibold text-soft">{key}</kbd>
                    </li>
                })
                .collect_view()}
        </ul>
    }
}
