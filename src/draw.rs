use crate::boxes::Rect;
use crate::font;
use image::{Rgb, RgbImage};

const LINE: i32 = 4;
const TEXT_SCALE: i32 = 4;
const PADDING: i32 = 4;
/// Letters are 5 pixels wide, plus 1 of space.
const LETTER_WIDTH: i32 = 6 * TEXT_SCALE;
const LETTER_HEIGHT: i32 = 9 * TEXT_SCALE;

pub fn color_for(class: usize) -> Rgb<u8> {
    match class {
        0 => Rgb([0, 255, 128]), // person
        1 => Rgb([255, 0, 200]), // bicycle
        2 => Rgb([255, 128, 0]), // car
        _ => {
            const OTHERS: [[u8; 3]; 5] = [
                [0, 190, 255],
                [255, 220, 0],
                [255, 110, 110],
                [180, 140, 255],
                [120, 230, 230],
            ];
            Rgb(OTHERS[class % OTHERS.len()])
        }
    }
}

pub fn labelled_box(photo: &mut RgbImage, area: Rect, label: &str, color: Rgb<u8>) {
    let (left, top) = (area.left as i32, area.top as i32);
    let (right, bottom) = (area.right as i32, area.bottom as i32);

    // In a box thinner than a line, the lines must not stick out.
    fill(photo, left, top, right, (top + LINE).min(bottom), color);
    fill(photo, left, (bottom - LINE).max(top), right, bottom, color);
    fill(photo, left, top, (left + LINE).min(right), bottom, color);
    fill(photo, (right - LINE).max(left), top, right, bottom, color);

    // The label sits above the box, but always stays inside the photo.
    let width = label.chars().count() as i32 * LETTER_WIDTH + 2 * PADDING;
    let height = LETTER_HEIGHT + 2 * PADDING;

    let x = left.min(photo.width() as i32 - width).max(0);
    let y = (top - height).max(0);

    fill(photo, x, y, x + width, y + height, color);
    text(photo, x + PADDING, y + PADDING, label);
}

fn text(photo: &mut RgbImage, x: i32, y: i32, text: &str) {
    for (i, character) in text.chars().enumerate() {
        let start = x + i as i32 * LETTER_WIDTH;
        for (row, pixels) in font::letter(character).iter().enumerate() {
            for (column, pixel) in pixels.bytes().enumerate() {
                if pixel == b'#' {
                    let px = start + column as i32 * TEXT_SCALE;
                    let py = y + row as i32 * TEXT_SCALE;
                    fill(
                        photo,
                        px,
                        py,
                        px + TEXT_SCALE,
                        py + TEXT_SCALE,
                        Rgb([0, 0, 0]),
                    );
                }
            }
        }
    }
}

/// Fills a rectangle, skipping anything outside the photo.
fn fill(photo: &mut RgbImage, left: i32, top: i32, right: i32, bottom: i32, color: Rgb<u8>) {
    let (width, height) = (photo.width() as i32, photo.height() as i32);

    for y in top.max(0)..bottom.min(height) {
        for x in left.max(0)..right.min(width) {
            photo.put_pixel(x as u32, y as u32, color);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const COLOR: Rgb<u8> = Rgb([255, 0, 0]);

    #[test]
    fn lines_stay_inside_a_tiny_box() {
        let mut photo = RgbImage::new(200, 200);
        let area = Rect {
            left: 100.0,
            top: 100.0,
            right: 102.0,
            bottom: 102.0,
        };
        labelled_box(&mut photo, area, "", COLOR);
        // The label ends at row 100, where the box starts.
        for (x, y, pixel) in photo.enumerate_pixels().filter(|(_, y, _)| *y >= 100) {
            let inside = (100..102).contains(&x) && (100..102).contains(&y);
            assert_eq!(*pixel == COLOR, inside, "at {x}, {y}");
        }
        // Left of the box, nothing is drawn at any height.
        assert!((0..200).all(|y| *photo.get_pixel(99, y) != COLOR));
    }

    #[test]
    fn capitals_are_visible() {
        assert_eq!(font::letter('T'), font::letter('t'));
    }
}
