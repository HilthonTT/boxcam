//! Object detection written from scratch: reading the model, running the
//! network and turning its output into boxes.

mod detector;
mod letterbox;
mod nms;
mod nn;
mod onnx;
mod yolo;

pub use detector::{Detector, Options};

/// The errors can cross threads, so apps can load models in the background.
pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;
