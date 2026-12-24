//! Measures how long one photo takes:
//! cargo run --release -p boxcam-vision --example speed -- models/yolov8n.onnx images/bus.jpg

use boxcam_vision::{Detector, Options};
use std::path::Path;
use std::time::{Duration, Instant};

const RUNS: usize = 30;

fn main() -> boxcam_vision::Result<()> {
    let mut args = std::env::args().skip(1);
    let (Some(model), Some(photo)) = (args.next(), args.next()) else {
        return Err("Usage: speed model.onnx photo.jpg".into());
    };
    let detector = Detector::load(Path::new(&model))?;
    let photo = image::open(photo)?.to_rgb8();

    for input_size in [320, 480, 640] {
        let options = Options {
            input_size,
            ..Options::default()
        };
        let mut times: Vec<Duration> = (0..RUNS)
            .map(|_| {
                let start = Instant::now();
                detector.detect(&photo, options);
                start.elapsed()
            })
            .collect();
        times.sort();
        let (best, typical) = (times[0], times[RUNS / 2]);
        println!("{input_size}: best {best:.1?}, typical {typical:.1?}");
    }
    Ok(())
}
