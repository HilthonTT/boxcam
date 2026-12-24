mod boxes;
mod draw;
mod engine;
mod font;
mod labels;
mod letterbox;
mod network;
mod tensor;
mod weights;

use std::error::Error;

fn main() -> Result<(), Box<dyn Error>> {
    let input = std::env::args()
        .nth(1)
        .ok_or("Usage: cargo run --release -- photo.jpg")?;
    let mut photo = image::open(&input)
        .map_err(|e| format!("Cannot open {input}: {e}"))?
        .to_rgb8();

    println!("The photo is {} x {} pixels", photo.width(), photo.height());

    let (square, placement) = letterbox::letterbox(&photo, 600);
    let rect = boxes::Rect {
        left: 50 as f32,
        right: 1000 as f32,
        top: 50 as f32,
        bottom: 300 as f32,
    };
    let area = placement.to_photo(rect, photo.width(), photo.height());

    draw::labelled_box(&mut photo, area, "Test", draw::color_for(0));
    photo
        .save("copy.png")
        .map_err(|e| format!("Cannot save copy.png: {e}"))?;

    Ok(())
}
