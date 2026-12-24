use leptos::prelude::*;

use crate::components::icons::Icon;

pub const BUTTON: &str = "inline-flex h-11 shrink-0 items-center justify-center gap-2 whitespace-nowrap rounded-control bg-raised px-5 text-sm font-semibold text-ink transition-colors duration-150 hover:bg-pressed disabled:opacity-40";
pub const BUTTON_PRIMARY: &str = "inline-flex h-11 shrink-0 items-center justify-center gap-2 whitespace-nowrap rounded-control bg-focus px-5 text-sm font-semibold text-on-focus transition-colors duration-150 hover:bg-focus-hi disabled:opacity-60";

#[component]
pub fn Spinner(#[prop(default = "h-6 w-6")] class: &'static str) -> impl IntoView {
    view! {
        <svg class=format!("{class} animate-spin") viewBox="0 0 24 24" fill="none" aria-hidden="true">
            <circle cx="12" cy="12" r="9.5" stroke="currentColor" stroke-opacity="0.25" stroke-width="2.5"></circle>
            <path d="M21.5 12a9.5 9.5 0 0 0-9.5-9.5" stroke="currentColor" stroke-width="2.5"></path>
        </svg>
    }
}

/// The corners of a viewfinder around something. They close in on it when
/// `closing` is set.
#[component]
pub fn Viewfinder(
    #[prop(optional, into)] closing: Signal<bool>,
    children: Children,
) -> impl IntoView {
    view! {
        <div class="grid h-full place-items-center p-6">
            <div
                class="viewfinder relative grid h-full max-h-[460px] w-full max-w-[760px] place-items-center"
                data-closing=move || closing.get().to_string()
            >
                <i></i>
                <i></i>
                <i></i>
                <i></i>
                <div class="flex flex-col items-center p-12 text-center">{children()}</div>
            </div>
        </div>
    }
}

/// A button with only an icon.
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
            class=move || {
                let color = if active.get() { "bg-raised text-focus" } else { "text-soft hover:bg-raised hover:text-ink" };
                format!("grid h-10 w-10 shrink-0 place-items-center rounded-control transition-colors duration-150 {color}")
            }
            on:click=move |_| on_click.run(())
        >
            {move || view! { <Icon name=icon.get()/> }}
        </button>
    }
}

/// A few choices next to each other, of which one is chosen.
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
        <div class="flex rounded-control bg-body p-1">
            {options
                .into_iter()
                .map(|(option, label)| view! {
                    <button
                        aria-pressed=move || (value.get() == option).to_string()
                        class=move || {
                            let color = if value.get() == option { "bg-ink text-body" } else { "text-soft hover:text-ink" };
                            format!("h-8 flex-1 rounded-[7px] text-[13px] font-semibold transition-colors duration-150 {color}")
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
            <span class=move || {
                let color = if value.get() { "bg-focus" } else { "bg-line" };
                format!("relative h-6 w-10 shrink-0 rounded-[7px] transition-colors duration-150 {color}")
            }>
                <span class=move || {
                    let place = if value.get() { "translate-x-4 bg-on-focus" } else { "bg-soft" };
                    format!("absolute top-1 left-1 h-4 w-4 rounded-[4px] transition-transform duration-150 {place}")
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
                <span class="tabular-nums text-soft">{move || format!("{}%", value.get())}</span>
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
