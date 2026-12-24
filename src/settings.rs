//! Choices that are remembered until the next start.

use boxcam_core::messages::Network;
use leptos::prelude::*;
use serde::de::DeserializeOwned;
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
    /// The network to use, if it is there.
    pub network: Network,
    /// Whether to write down what the camera sees.
    pub remember: bool,
    /// How many days to remember it, or 0 for always.
    pub keep_days: u32,
}

impl Default for Values {
    fn default() -> Self {
        Self {
            input_size: 480,
            min_confidence: 0.4,
            mirrored: true,
            show_confidence: true,
            network: Network::Nano,
            // Pictures of people are only kept when someone asks for it.
            remember: false,
            keep_days: 30,
        }
    }
}

#[derive(Clone, Copy)]
pub struct Settings(pub RwSignal<Values>);

impl Settings {
    pub fn provide() {
        provide_context(Self(remembered(KEY)));
    }
}

/// A signal that has the same value again at the next start.
pub fn remembered<T>(key: &'static str) -> RwSignal<T>
where
    T: Default + Serialize + DeserializeOwned + Send + Sync + 'static,
{
    let stored = storage()
        .and_then(|storage| storage.get_item(key).ok()?)
        .and_then(|text| serde_json::from_str(&text).ok());
    let value = RwSignal::new(stored.unwrap_or_default());
    Effect::new(move |_| {
        let text = value.with(|value| serde_json::to_string(value));
        if let (Some(storage), Ok(text)) = (storage(), text) {
            // Not being able to remember something is no reason to stop.
            let _ = storage.set_item(key, &text);
        }
    });
    value
}

pub fn settings() -> RwSignal<Values> {
    expect_context::<Settings>().0
}

fn storage() -> Option<web_sys::Storage> {
    window().local_storage().ok()?
}
