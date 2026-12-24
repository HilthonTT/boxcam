use crate::Result;
use crate::letterbox::letterbox;
use crate::nms::remove_duplicates;
use crate::yolo::Yolo;
use boxcam_core::Detection;
use image::RgbImage;
use std::path::Path;

/// Two boxes of the same class overlapping more than this are one object.
const MAX_OVERLAP: f32 = 0.45;

#[derive(Clone, Copy, Debug)]
pub struct Options {
    /// Longest side, in pixels, of what the network sees. Smaller is faster, but
    /// misses small things. The model was trained with 640.
    pub input_size: u32,
    /// Ignore detections the model is less sure about than this, from 0 to 1.
    pub min_confidence: f32,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            input_size: 640,
            min_confidence: 0.35,
        }
    }
}

/// Finds objects in photos of any size.
pub struct Detector {
    model: Yolo,
}

impl Detector {
    pub fn load(model: &Path) -> Result<Self> {
        Ok(Self {
            model: Yolo::load(model)?,
        })
    }

    /// Returns one box per object, the most certain first.
    pub fn detect(&self, photo: &RgbImage, options: Options) -> Vec<Detection> {
        let (boxed, placement) = letterbox(photo, options.input_size);
        // The network proposes several boxes for each object.
        let candidates = self.model.detect(&boxed, options.min_confidence);
        let mut found = remove_duplicates(candidates, MAX_OVERLAP);
        for detection in &mut found {
            detection.area = placement.to_photo(detection.area, photo.width(), photo.height());
        }
        found
    }
}
