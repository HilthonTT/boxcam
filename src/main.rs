mod boxes;
mod draw;
mod engine;
mod font;
mod labels;
mod letterbox;
mod network;
mod tensor;
mod weights;

use image::{DynamicImage, ImageDecoder, ImageReader, RgbImage};
use std::error::Error;
use std::path::{Path, PathBuf};
use std::time::Instant;

const MODEL_PATH: &str = "models/yolov8n.onnx";
/// Ignore detections the model is less sure about than this.
const MIN_CONFIDENCE: f32 = 0.35;
/// Two boxes of the same class overlapping more than this are one object.
const MAX_OVERLAP: f32 = 0.45;

fn main() -> Result<(), Box<dyn Error>> {
    let input = std::env::args()
        .nth(1)
        .ok_or("Usage: cargo run --release -- photo.jpg")?;
    let mut photo = open_photo(&input).map_err(|e| format!("Cannot open {input}: {e}"))?;

    let model = engine::Engine::load(MODEL_PATH)?;

    // 1. Shrink the photo to the square the network expects.
    let start = Instant::now();
    let (square, placement) = letterbox::letterbox(&photo, engine::INPUT_SIZE);
    // 2. Run the network, which proposes thousands of candidate boxes.
    let candidates = model.detect(&square, MIN_CONFIDENCE);
    // 3. Keep one box per object.
    let kept = boxes::remove_duplicates(candidates, MAX_OVERLAP);
    println!("{} objects in {:.0?}", kept.len(), start.elapsed());

    // 4. Move the boxes back to photo coordinates and draw them.
    for found in &kept {
        let area = placement.to_photo(found.area, photo.width(), photo.height());
        let name = labels::COCO[found.class];
        println!("  {name:<14} {:.0}%", found.confidence * 100.0);
        draw::labelled_box(&mut photo, area, name, draw::color_for(found.class));
    }

    std::fs::create_dir_all("output")?;
    let output = output_path(&input);
    photo.save(&output)?;
    println!("Saved {}", output.display());
    Ok(())
}

/// Opens a photo the right way up. Phones often store photos sideways, with a
/// note (EXIF orientation) saying how to turn them.
fn open_photo(path: &str) -> Result<RgbImage, Box<dyn Error>> {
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
