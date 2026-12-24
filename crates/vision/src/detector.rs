use crate::Result;
use crate::letterbox::letterbox;
use crate::nms::remove_duplicates;
use crate::yolo::{INPUT_SIZE, Yolo};
use boxcam_core::Detection;
use image::RgbImage;
use std::path::Path;

/// Two boxes of the same class overlapping more than this are one object.
const MAX_OVERLAP: f32 = 0.45;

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
    pub fn detect(&self, photo: &RgbImage, min_confidence: f32) -> Vec<Detection> {
        // Shrink the photo to the square the network expects.
        let (square, placement) = letterbox(photo, INPUT_SIZE);
        // The network proposes several boxes for each object.
        let candidates = self.model.detect(&square, min_confidence);
        let mut found = remove_duplicates(candidates, MAX_OVERLAP);
        for detection in &mut found {
            detection.area = placement.to_photo(detection.area, photo.width(), photo.height());
        }
        found
    }
}
