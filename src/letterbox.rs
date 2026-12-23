use crate::boxes::Rect;
use image::{Rgb, RgbImage};

/// Remembers how the photo was placed, so boxes can be mapped back.
pub struct Placement {
    scale: f32,
    left: f32,
    top: f32,
}

pub fn letterbox(photo: &RgbImage, size: u32) -> (RgbImage, Placement) {
    let (width, height) = photo.dimensions();
    let scale = size as f32 / width.max(height) as f32;
    let new_width = ((width as f32 * scale).round() as u32).clamp(1, size);
    let new_height = ((height as f32 * scale).round() as u32).clamp(1, size);
    let left = (size - new_width) / 2;
    let top = (size - new_height) / 2;

    let mut square = RgbImage::from_pixel(size, size, Rgb([114, 114, 114]));
    for y in 0..new_height {
        for x in 0..new_width {
            // Which point of the photo does the centre of this pixel come from?
            let from_x = (x as f32 + 0.5) / scale - 0.5;
            let from_y = (y as f32 + 0.5) / scale - 0.5;
            square.put_pixel(left + x, top + y, blend(photo, from_x, from_y));
        }
    }

    let placement = Placement {
        scale,
        left: left as f32,
        top: top as f32,
    };
    (square, placement)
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
        let (square, placement) = letterbox(&RgbImage::new(200, 100), 640);
        assert_eq!(square.dimensions(), (640, 640));
        // A 2:1 photo fills the width and leaves 160 grey pixels above and below.
        let area = Rect {
            left: 0.0,
            top: 160.0,
            right: 640.0,
            bottom: 480.0,
        };
        let back = placement.to_photo(area, 200, 100);
        assert_eq!(
            back,
            Rect {
                left: 0.0,
                top: 0.0,
                right: 200.0,
                bottom: 100.0
            }
        );
    }
}
