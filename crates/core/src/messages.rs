//! What the desktop app and its interface tell each other.

use crate::Detection;
use serde::{Deserialize, Serialize};

/// Headers that describe the pixels sent along with a `detect` request.
pub mod headers {
    pub const WIDTH: &str = "x-width";
    pub const HEIGHT: &str = "x-height";
    pub const INPUT_SIZE: &str = "x-input-size";
    pub const MIN_CONFIDENCE: &str = "x-min-confidence";
    pub const NETWORK: &str = "x-network";
    /// A [`super::Sighting`] as JSON, sent along with its picture.
    pub const SIGHTING: &str = "x-sighting";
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
    /// These networks are there, from fast to accurate.
    Ready { networks: Vec<Network> },
    /// There is no model yet. It can be put at `expected`.
    Missing { expected: String },
    /// There is a model at `path`, but it can't be used.
    Broken { path: String, reason: String },
}

/// The sizes of YOLOv8. A bigger network is more accurate, but slower.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Network {
    Nano,
    Small,
    Medium,
    Large,
    Huge,
}

impl Network {
    pub const ALL: [Self; 5] = [
        Self::Nano,
        Self::Small,
        Self::Medium,
        Self::Large,
        Self::Huge,
    ];

    /// The letter that Ultralytics uses for it.
    pub fn letter(self) -> char {
        match self {
            Self::Nano => 'n',
            Self::Small => 's',
            Self::Medium => 'm',
            Self::Large => 'l',
            Self::Huge => 'x',
        }
    }

    pub fn from_letter(letter: char) -> Option<Self> {
        Self::ALL.into_iter().find(|size| size.letter() == letter)
    }

    pub fn file(self) -> String {
        format!("yolov8{}.onnx", self.letter())
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Nano => "Nano",
            Self::Small => "Small",
            Self::Medium => "Medium",
            Self::Large => "Large",
            Self::Huge => "Huge",
        }
    }
}

/// One kind of object that was in view for a while. Moments are in milliseconds
/// since 1970.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Sighting {
    /// Position in [`crate::labels::COCO`].
    pub class: usize,
    pub from: i64,
    pub until: i64,
    /// The most that were in view at once.
    pub most: usize,
    pub confidence: f32,
}

/// A sighting from the history.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Remembered {
    pub sighting: Sighting,
    /// The path of its picture, if there is one.
    pub picture: Option<String>,
}

/// A photo or recording that was saved.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Capture {
    pub path: String,
    pub name: String,
    pub is_video: bool,
    /// In milliseconds since 1970.
    pub made: i64,
    pub bytes: u64,
}
