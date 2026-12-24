use boxcam_core::Rect;
use image::{Rgb, RgbImage};
use rayon::prelude::*;

/// The network halves the resolution five times, so sizes must divide by 32.
const STEP: u32 = 32;

/// Remembers how the photo was placed, so boxes can be mapped back.
pub struct Placement {
    scale: f32,
    left: f32,
    top: f32,
}

/// Shrinks (or enlarges) the photo until its longest side is `size` pixels, and
/// adds grey bars where the other side isn't a multiple of 32.
pub fn letterbox(photo: &RgbImage, size: u32) -> (RgbImage, Placement) {
    let size = size.next_multiple_of(STEP);
    let (width, height) = photo.dimensions();
    let scale = size as f32 / width.max(height) as f32;
    let new_width = ((width as f32 * scale).round() as u32).clamp(1, size);
    let new_height = ((height as f32 * scale).round() as u32).clamp(1, size);
    let full_width = new_width.next_multiple_of(STEP);
    let full_height = new_height.next_multiple_of(STEP);
    let left = (full_width - new_width) / 2;
    let top = (full_height - new_height) / 2;

    let mut boxed = RgbImage::from_pixel(full_width, full_height, Rgb([114, 114, 114]));
    let rows = boxed
        .par_chunks_mut(full_width as usize * 3)
        .skip(top as usize);
    rows.take(new_height as usize)
        .enumerate()
        .for_each(|(y, row)| {
            let pixels = row.as_chunks_mut::<3>().0.iter_mut().skip(left as usize);
            for (x, pixel) in pixels.take(new_width as usize).enumerate() {
                // Which point of the photo does the centre of this pixel come from?
                let from_x = (x as f32 + 0.5) / scale - 0.5;
                let from_y = (y as f32 + 0.5) / scale - 0.5;
                *pixel = blend(photo, from_x, from_y).0;
            }
        });

    let placement = Placement {
        scale,
        left: left as f32,
        top: top as f32,
    };
    (boxed, placement)
}

fn blend(photo: &RgbImage, x: f32, y: f32) -> Rgb<u8> {
    let (max_x, max_y) = (photo.width() - 1, photo.height() - 1);
    let (x, y) = (x.clamp(0.0, max_x as f32), y.clamp(0.0, max_y as f32));
    let (x0, y0) = (x as u32, y as u32);
    let (x1, y1) = ((x0 + 1).min(max_x), (y0 + 1).min(max_y));
    let (mix_x, mix_y) = (x - x0 as f32, y - y0 as f32);

    let mut result = [0u8; 3];
    for (channel, value) in result.iter_mut().enumerate() {
        let at = |px, py| photo.get_pixel(px, py)[channel] as f32;
        let upper = at(x0, y0) * (1.0 - mix_x) + at(x1, y0) * mix_x;
        let lower = at(x0, y1) * (1.0 - mix_x) + at(x1, y1) * mix_x;
        *value = (upper * (1.0 - mix_y) + lower * mix_y).round() as u8;
    }

    Rgb(result)
}

impl Placement {
    pub fn to_photo(&self, area: Rect, width: u32, height: u32) -> Rect {
        let x = |value: f32| ((value - self.left) / self.scale).clamp(0.0, width as f32);
        let y = |value: f32| ((value - self.top) / self.scale).clamp(0.0, height as f32);
        Rect {
            left: x(area.left),
            top: y(area.top),
            right: x(area.right),
            bottom: y(area.bottom),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whole_photo_maps_back_to_itself() {
        let (boxed, placement) = letterbox(&RgbImage::new(200, 90), 640);
        // The photo becomes 640 x 288, which already divides by 32.
        assert_eq!(boxed.dimensions(), (640, 288));
        let area = Rect {
            left: 0.0,
            top: 0.0,
            right: 640.0,
            bottom: 288.0,
        };
        let back = placement.to_photo(area, 200, 90);
        let whole = Rect {
            left: 0.0,
            top: 0.0,
            right: 200.0,
            bottom: 90.0,
        };
        assert_eq!(back, whole);
    }

    #[test]
    fn bars_fill_up_to_a_multiple_of_32() {
        let white = RgbImage::from_pixel(100, 50, Rgb([255; 3]));
        let (boxed, placement) = letterbox(&white, 100);
        // 100 is rounded up to 128, so the photo is 128 x 64 and needs no bars.
        assert_eq!(boxed.dimensions(), (128, 64));
        assert!(boxed.pixels().all(|pixel| pixel.0 == [255; 3]));

        let white = RgbImage::from_pixel(128, 50, Rgb([255; 3]));
        let (boxed, placement_with_bars) = letterbox(&white, 128);
        assert_eq!(boxed.dimensions(), (128, 64));
        let grey = |y: u32| boxed.get_pixel(64, y).0 == [114; 3];
        assert_eq!(
            (grey(6), grey(7), grey(56), grey(57)),
            (true, false, false, true)
        );
        assert_eq!((placement.top, placement_with_bars.top), (0.0, 7.0));
    }
}
