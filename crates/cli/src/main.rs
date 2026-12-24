mod draw;
mod font;

use boxcam_core::labels;
use boxcam_vision::Detector;
use image::{DynamicImage, ImageDecoder, ImageReader, Rgb, RgbImage};
use std::error::Error;
use std::path::{Path, PathBuf};
use std::time::Instant;

const MODEL_PATH: &str = "models/yolov8n.onnx";
/// Ignore detections the model is less sure about than this.
const MIN_CONFIDENCE: f32 = 0.35;

fn main() -> Result<(), Box<dyn Error + Send + Sync>> {
    let input = std::env::args()
        .nth(1)
        .ok_or("Usage: cargo run --release -p boxcam-cli -- photo.jpg")?;
    let mut photo = open_photo(&input).map_err(|e| format!("Cannot open {input}: {e}"))?;

    let detector = Detector::load(Path::new(MODEL_PATH))?;

    let start = Instant::now();
    let found = detector.detect(&photo, MIN_CONFIDENCE);
    println!("{} objects in {:.0?}", found.len(), start.elapsed());

    for detection in &found {
        let name = labels::COCO[detection.class];
        println!("  {name:<14} {:.0}%", detection.confidence * 100.0);
        let color = Rgb(labels::color_for(detection.class));
        draw::labelled_box(&mut photo, detection.area, name, color);
    }

    std::fs::create_dir_all("output")?;
    let output = output_path(&input);
    photo.save(&output)?;
    println!("Saved {}", output.display());
    Ok(())
}

/// Opens a photo the right way up. Phones often store photos sideways, with a
/// note (EXIF orientation) saying how to turn them.
fn open_photo(path: &str) -> Result<RgbImage, Box<dyn Error + Send + Sync>> {
    let mut decoder = ImageReader::open(path)?.into_decoder()?;
    let orientation = decoder.orientation()?;
    let mut photo = DynamicImage::from_decoder(decoder)?;
    photo.apply_orientation(orientation);
    Ok(photo.to_rgb8())
}

fn output_path(input: &str) -> PathBuf {
    // Not `with_extension`: that would turn "trip.day1" into "trip.jpg".
    let mut name = Path::new(input).file_stem().unwrap_or_default().to_owned();
    name.push(".jpg");
    Path::new("output").join(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn output_keeps_dots_in_the_name() {
        assert_eq!(output_path("a/bus.png"), Path::new("output/bus.jpg"));
        assert_eq!(
            output_path("trip.day1.jpg"),
            Path::new("output/trip.day1.jpg")
        );
    }
}
