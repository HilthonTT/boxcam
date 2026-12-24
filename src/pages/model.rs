use boxcam_core::messages::ModelStatus;
use leptos::prelude::*;

use crate::components::icons::Icon;
use crate::components::ui::{BUTTON_PRIMARY, Viewfinder};

/// Shown instead of the other pages while there is no model that works.
#[component]
pub fn ModelPage(status: Result<ModelStatus, String>, retry: Callback<()>) -> impl IntoView {
    let (title, text, detail) = match status {
        Ok(ModelStatus::Ready { .. }) => ("The model is ready", "", None),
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
        <Viewfinder>
            <h1 class="wide text-4xl font-bold tracking-tight">{title}</h1>
            <p class="mt-3 max-w-md leading-relaxed text-soft">{text}</p>
            {detail.map(|detail| view! {
                <pre class="mt-5 max-h-40 w-full max-w-lg select-text overflow-y-auto whitespace-pre-wrap break-all rounded-control bg-raised px-4 py-3 text-left font-mono text-xs">{detail}</pre>
            })}
            <button class=format!("{BUTTON_PRIMARY} mt-7") on:click=move |_| retry.run(())>
                <Icon name="refresh" class="h-4 w-4"/>
                "Try again"
            </button>
        </Viewfinder>
    }
}
