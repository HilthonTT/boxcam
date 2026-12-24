use leptos::prelude::*;

use crate::components::icons::Icon;

pub const BUTTON: &str = "inline-flex shrink-0 items-center whitespace-nowrap justify-center gap-2 rounded-pill bg-raised px-4 py-2 text-sm font-medium text-text transition-colors duration-150 hover:bg-hover disabled:opacity-50";
pub const BUTTON_PRIMARY: &str = "inline-flex shrink-0 items-center whitespace-nowrap justify-center gap-2 rounded-pill bg-accent px-5 py-2.5 text-sm font-semibold text-white transition-colors duration-150 hover:bg-accent-hi disabled:opacity-50";

#[component]
pub fn Spinner(#[prop(default = "h-6 w-6")] class: &'static str) -> impl IntoView {
    view! {
        <svg class=format!("{class} animate-spin text-accent-fg") viewBox="0 0 24 24" fill="none">
            <circle cx="12" cy="12" r="9.5" stroke="currentColor" stroke-opacity="0.2" stroke-width="2.5"></circle>
            <path d="M21.5 12a9.5 9.5 0 0 0-9.5-9.5" stroke="currentColor" stroke-width="2.5" stroke-linecap="round"></path>
        </svg>
    }
}

/// A round button with only an icon, for on top of the camera.
#[component]
pub fn IconButton(
    #[prop(into)] icon: Signal<&'static str>,
    /// What it does, for the tooltip and for screen readers.
    #[prop(into)]
    label: Signal<&'static str>,
    #[prop(optional, into)] active: Signal<bool>,
    on_click: Callback<()>,
) -> impl IntoView {
    view! {
        <button
            title=label
            aria-label=label
            class=move || if active.get() {
                "grid h-10 w-10 shrink-0 place-items-center rounded-full bg-accent-bg text-accent-fg transition-colors duration-150"
            } else {
                "grid h-10 w-10 shrink-0 place-items-center rounded-full text-text transition-colors duration-150 hover:bg-white/10"
            }
            on:click=move |_| on_click.run(())
        >
            {move || view! { <Icon name=icon.get()/> }}
        </button>
    }
}

/// Pill-style segmented control.
#[component]
pub fn Segments<T>(
    options: Vec<(T, &'static str)>,
    #[prop(into)] value: Signal<T>,
    on_change: Callback<T>,
) -> impl IntoView
where
    T: Copy + PartialEq + Send + Sync + 'static,
{
    view! {
        <div class="flex gap-1 rounded-pill bg-bg p-1">
            {options
                .into_iter()
                .map(|(option, label)| view! {
                    <button
                        aria-pressed=move || (value.get() == option).to_string()
                        class=move || if value.get() == option {
                            "flex-1 rounded-pill bg-raised px-3 py-1.5 text-xs font-medium text-text"
                        } else {
                            "flex-1 rounded-pill px-3 py-1.5 text-xs text-muted transition-colors duration-150 hover:text-text"
                        }
                        on:click=move |_| on_change.run(option)
                    >{label}</button>
                })
                .collect_view()}
        </div>
    }
}

#[component]
pub fn Toggle(
    label: &'static str,
    #[prop(into)] value: Signal<bool>,
    on_change: Callback<bool>,
) -> impl IntoView {
    view! {
        <button
            role="switch"
            aria-checked=move || value.get().to_string()
            class="flex w-full items-center justify-between gap-3 text-left text-sm"
            on:click=move |_| on_change.run(!value.get_untracked())
        >
            {label}
            <span class=move || if value.get() {
                "relative h-5 w-9 shrink-0 rounded-pill bg-accent transition-colors duration-150"
            } else {
                "relative h-5 w-9 shrink-0 rounded-pill bg-active transition-colors duration-150"
            }>
                <span class=move || if value.get() {
                    "absolute top-0.5 left-[18px] h-4 w-4 rounded-full bg-white transition-all duration-150 ease-out"
                } else {
                    "absolute top-0.5 left-0.5 h-4 w-4 rounded-full bg-gray-300 transition-all duration-150 ease-out"
                }></span>
            </span>
        </button>
    }
}

/// A slider for percentages.
#[component]
pub fn Slider(
    label: &'static str,
    min: u32,
    max: u32,
    #[prop(into)] value: Signal<u32>,
    on_change: Callback<u32>,
) -> impl IntoView {
    let fill = move || (value.get().clamp(min, max) - min) * 100 / (max - min);
    view! {
        <label class="block">
            <span class="mb-1 flex items-center justify-between text-sm">
                {label}
                <span class="tabular-nums text-muted">{move || format!("{}%", value.get())}</span>
            </span>
            <input
                type="range"
                class="slider"
                min=min
                max=max
                step="5"
                style=move || format!("--fill: {}%", fill())
                prop:value=move || value.get().to_string()
                on:input=move |event| {
                    if let Ok(value) = event_target_value(&event).parse() {
                        on_change.run(value);
                    }
                }
            />
        </label>
    }
}
