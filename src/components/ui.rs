use boxcam_core::labels::color_for;
use leptos::prelude::*;

use crate::components::icons::Icon;

pub const BUTTON: &str = "inline-flex h-10 shrink-0 items-center justify-center gap-2 whitespace-nowrap rounded-full bg-raised px-5 text-sm font-semibold text-ink transition-colors duration-150 hover:bg-hover disabled:opacity-40";
pub const BUTTON_PRIMARY: &str = "inline-flex h-10 shrink-0 items-center justify-center gap-2 whitespace-nowrap rounded-full bg-ink px-5 text-sm font-semibold text-bg transition-colors duration-150 hover:bg-white disabled:opacity-60";
pub const FIELD: &str =
    "h-10 w-full rounded-full bg-raised px-4 text-sm text-ink placeholder:text-faint";

/// A page that scrolls, with a title and room for buttons next to it.
#[component]
pub fn PageFrame(
    title: &'static str,
    #[prop(optional, into)] actions: ViewFn,
    children: Children,
) -> impl IntoView {
    view! {
        <div class="absolute inset-0 overflow-y-auto">
            <div class="mx-auto flex max-w-6xl flex-col gap-6 px-10 py-9">
                <header class="flex min-h-10 flex-wrap items-center justify-between gap-4">
                    <h1 class="text-[26px] font-bold tracking-tight">{title}</h1>
                    <div class="flex items-center gap-2">{actions.run()}</div>
                </header>
                {children()}
            </div>
        </div>
    }
}

/// Shown where there is nothing yet, with what to do about it.
#[component]
pub fn Empty(
    icon: &'static str,
    title: &'static str,
    text: &'static str,
    #[prop(optional)] children: Option<Children>,
) -> impl IntoView {
    view! {
        <div class="rise flex flex-col items-center rounded-card bg-surface px-8 py-20 text-center">
            <div class="mb-5 grid h-14 w-14 place-items-center rounded-2xl bg-raised text-soft">
                <Icon name=icon class="h-6 w-6"/>
            </div>
            <h2 class="text-lg font-semibold">{title}</h2>
            <p class="mt-1.5 max-w-sm text-sm leading-relaxed text-soft">{text}</p>
            {children.map(|children| view! { <div class="mt-6">{children()}</div> })}
        </div>
    }
}

/// The colour of a kind of object, the same as its boxes.
#[component]
pub fn Swatch(class: usize) -> impl IntoView {
    let [r, g, b] = color_for(class);
    view! { <span class="h-2.5 w-2.5 shrink-0 rounded-full" style=format!("background: rgb({r} {g} {b})")></span> }
}

#[component]
pub fn Spinner(#[prop(default = "h-6 w-6")] class: &'static str) -> impl IntoView {
    view! {
        <svg class=format!("{class} animate-spin") viewBox="0 0 24 24" fill="none" aria-hidden="true">
            <circle cx="12" cy="12" r="9.5" stroke="currentColor" stroke-opacity="0.25" stroke-width="2.5"></circle>
            <path d="M21.5 12a9.5 9.5 0 0 0-9.5-9.5" stroke="currentColor" stroke-width="2.5"></path>
        </svg>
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
                let color = if active.get() { "bg-white/15 text-ink" } else { "text-soft hover:bg-white/10 hover:text-ink" };
                format!("grid h-10 w-10 shrink-0 place-items-center rounded-full transition-colors duration-150 {color}")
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
        <div class="flex rounded-full bg-raised p-1">
            {options
                .into_iter()
                .map(|(option, label)| view! {
                    <button
                        aria-pressed=move || (value.get() == option).to_string()
                        class=move || {
                            let color = if value.get() == option { "bg-ink text-bg" } else { "text-soft hover:text-ink" };
                            format!("h-8 flex-1 px-4 rounded-full text-[13px] font-semibold transition-colors duration-150 {color}")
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
                let color = if value.get() { "bg-ink" } else { "bg-hover" };
                format!("relative h-6 w-10 shrink-0 rounded-full transition-colors duration-150 {color}")
            }>
                <span class=move || {
                    let place = if value.get() { "translate-x-4 bg-bg" } else { "bg-soft" };
                    format!("absolute top-1 left-1 h-4 w-4 rounded-full transition-transform duration-150 {place}")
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
