//! What the desktop app and its interface tell each other.

use crate::Detection;
use serde::{Deserialize, Serialize};

/// Headers that describe the pixels sent along with a `detect` request.
pub mod headers {
    pub const WIDTH: &str = "x-width";
    pub const HEIGHT: &str = "x-height";
    pub const INPUT_SIZE: &str = "x-input-size";
    pub const MIN_CONFIDENCE: &str = "x-min-confidence";
}

/// What was found in one frame.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Report {
    /// In pixels of the frame that was sent, the most certain first.
    pub detections: Vec<Detection>,
    /// How long the network took.
    pub milliseconds: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum ModelStatus {
    Ready,
    /// There is no model yet. It can be put at `expected`.
    Missing {
        expected: String,
    },
    /// There is a model at `path`, but it can't be used.
    Broken {
        path: String,
        reason: String,
    },
}
