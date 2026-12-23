mod boxes;

use std::error::Error;

fn main() -> Result<(), Box<dyn Error>> {
    let input = std::env::args()
        .nth(1)
        .ok_or("Usage: cargo run --release -- photo.jpg")?;
    let photo = image::open(&input)
        .map_err(|e| format!("Cannot open {input}: {e}"))?
        .to_rgb8();

    println!("The photo is {} x {} pixels", photo.width(), photo.height());

    Ok(())
}
