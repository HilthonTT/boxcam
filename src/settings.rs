//! Choices that are remembered until the next start.

use leptos::prelude::*;
use serde::{Deserialize, Serialize};

const KEY: &str = "boxcam.settings";

#[derive(Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Values {
    /// Longest side of what the network sees, in pixels.
    pub input_size: u32,
    /// From 0 to 1.
    pub min_confidence: f32,
    pub mirrored: bool,
    pub show_confidence: bool,
}

impl Default for Values {
    fn default() -> Self {
        Self {
            input_size: 480,
            min_confidence: 0.4,
            mirrored: true,
            show_confidence: true,
        }
    }
}

#[derive(Clone, Copy)]
pub struct Settings(pub RwSignal<Values>);

impl Settings {
    pub fn provide() {
        let stored = storage()
            .and_then(|storage| storage.get_item(KEY).ok()?)
            .and_then(|text| serde_json::from_str(&text).ok());
        let values = RwSignal::new(stored.unwrap_or_default());
        Effect::new(move |_| {
            if let (Some(storage), Ok(text)) = (storage(), serde_json::to_string(&values.get())) {
                // Not being able to remember the settings is no reason to stop.
                let _ = storage.set_item(KEY, &text);
            }
        });
        provide_context(Self(values));
    }
}

pub fn settings() -> RwSignal<Values> {
    expect_context::<Settings>().0
}

fn storage() -> Option<web_sys::Storage> {
    window().local_storage().ok()?
}
