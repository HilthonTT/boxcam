use boxcam_core::messages::ModelStatus;
use leptos::prelude::*;

use crate::components::icons::Icon;
use crate::components::ui::BUTTON_PRIMARY;

/// Shown instead of the other pages while there is no model that works.
#[component]
pub fn ModelPage(status: Result<ModelStatus, String>, retry: Callback<()>) -> impl IntoView {
    let (title, text, detail) = match status {
        Ok(ModelStatus::Ready) => ("The model is ready", "", None),
        Ok(ModelStatus::Missing { expected }) => (
            "One file is missing",
            "boxcam needs a trained YOLOv8 model to recognise things. The README explains how to make one. Put it here:",
            Some(expected),
        ),
        Ok(ModelStatus::Broken { path, reason }) => (
            "The model can't be used",
            "Replace this file with a YOLOv8 model in ONNX format:",
            Some(format!("{path}\n\n{reason}")),
        ),
        Err(error) => (
            "The model didn't load",
            "Something went wrong:",
            Some(error),
        ),
    };
    view! {
        <div class="grid h-full place-items-center p-8">
            <div class="animate-fade-in flex max-w-lg flex-col items-center text-center">
                <div class="mb-5 grid h-16 w-16 place-items-center rounded-2xl bg-accent-bg text-accent-fg">
                    <Icon name="box" class="h-8 w-8"/>
                </div>
                <h1 class="text-2xl font-semibold tracking-tight">{title}</h1>
                <p class="mt-2 text-sm leading-relaxed text-muted">{text}</p>
                {detail.map(|detail| view! {
                    <pre class="mt-4 w-full select-text whitespace-pre-wrap break-all rounded-xl bg-surface px-4 py-3 text-left font-mono text-xs text-text">{detail}</pre>
                })}
                <button class=format!("{BUTTON_PRIMARY} mt-6") on:click=move |_| retry.run(())>
                    <Icon name="refresh" class="h-4 w-4"/>
                    "Try again"
                </button>
            </div>
        </div>
    }
}
