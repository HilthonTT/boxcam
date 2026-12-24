//! Draws the labelled boxes on top of the camera.

use boxcam_core::labels::{COCO, color_for};
use boxcam_core::{Detection, Rect};
use leptos::prelude::window;
use wasm_bindgen::JsValue;
use web_sys::{CanvasRenderingContext2d, HtmlCanvasElement};

use super::{Picture, context, resize};
use crate::settings::Values;

/// What was found, in a frame of this size.
#[derive(Clone, Default, PartialEq)]
pub struct Found {
    pub width: f32,
    pub height: f32,
    pub detections: Vec<Detection>,
}

/// Draws on a canvas that covers the picture and is as sharp as the screen.
pub fn draw(
    canvas: &HtmlCanvasElement,
    picture: &Picture,
    found: &Found,
    look: Values,
) -> Result<(), JsValue> {
    let Some((width, height)) = picture.size() else {
        return Ok(());
    };
    let (room_x, room_y) = picture.room();
    let density = window().device_pixel_ratio();
    let zoom = (room_x / width).min(room_y / height) * density;
    resize(canvas, width * zoom, height * zoom);
    let (width, height) = (canvas.width().into(), canvas.height().into());
    let context = context(canvas)?;
    context.clear_rect(0.0, 0.0, width, height);
    boxes(&context, width, height, density, found, look)
}

/// The picture with its boxes, in the resolution of the picture.
pub fn compose(
    canvas: &HtmlCanvasElement,
    picture: &Picture,
    found: &Found,
    look: Values,
) -> Result<(), JsValue> {
    let Some((width, height)) = picture.size() else {
        return Ok(());
    };
    resize(canvas, width, height);
    let context = context(canvas)?;
    context.save();
    if look.mirrored {
        context.translate(width, 0.0)?;
        context.scale(-1.0, 1.0)?;
    }
    picture.draw(&context, width, height)?;
    context.restore();

    let unit = (width.max(height) / 1100.0).max(0.6);
    boxes(&context, width, height, unit, found, look)
}

/// `unit` is how many pixels of the canvas look like one on the screen.
fn boxes(
    context: &CanvasRenderingContext2d,
    width: f64,
    height: f64,
    unit: f64,
    found: &Found,
    look: Values,
) -> Result<(), JsValue> {
    if found.width <= 0.0 || found.height <= 0.0 {
        return Ok(());
    }
    context.set_font(&format!(
        "600 {}px Inter, system-ui, sans-serif",
        13.0 * unit
    ));
    context.set_text_baseline("middle");

    // The most certain one is drawn last, so it ends up on top.
    for detection in found.detections.iter().rev() {
        let area = place(detection.area, found, look.mirrored);
        let (x, y) = (f64::from(area.left) * width, f64::from(area.top) * height);
        let box_width = f64::from(area.right - area.left) * width;
        let box_height = f64::from(area.bottom - area.top) * height;
        let [r, g, b] = color_for(detection.class);
        let radius = (8.0 * unit).min(box_width / 2.0).min(box_height / 2.0);

        context.begin_path();
        context.round_rect_with_f64(x, y, box_width, box_height, radius)?;
        context.set_fill_style_str(&format!("rgb({r} {g} {b} / 0.08)"));
        context.fill();
        context.set_stroke_style_str(&format!("rgb({r} {g} {b})"));
        context.set_line_width(2.5 * unit);
        context.stroke();

        let name = COCO[detection.class];
        let label = if look.show_confidence {
            format!("{name} {:.0}%", detection.confidence * 100.0)
        } else {
            name.to_string()
        };
        let label_width = context.measure_text(&label)?.width() + 16.0 * unit;
        let label_height = 24.0 * unit;
        // Above the box if there is room, and always inside the picture.
        let label_x = x.min(width - label_width).max(0.0);
        let above = y - label_height - 4.0 * unit;
        let label_y = if above >= 0.0 { above } else { y + 6.0 * unit };
        context.begin_path();
        context.round_rect_with_f64(label_x, label_y, label_width, label_height, 7.0 * unit)?;
        context.set_fill_style_str(&format!("rgb({r} {g} {b})"));
        context.fill();
        context.set_fill_style_str("#111113");
        context.fill_text(&label, label_x + 8.0 * unit, label_y + label_height / 2.0)?;
    }
    Ok(())
}

/// Turns pixels into fractions of the frame, from 0 to 1.
fn place(area: Rect, found: &Found, mirrored: bool) -> Rect {
    let (left, right) = (area.left / found.width, area.right / found.width);
    let (left, right) = if mirrored {
        (1.0 - right, 1.0 - left)
    } else {
        (left, right)
    };
    Rect {
        left,
        right,
        top: area.top / found.height,
        bottom: area.bottom / found.height,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mirroring_swaps_left_and_right() {
        let found = Found {
            width: 100.0,
            height: 50.0,
            detections: vec![],
        };
        let area = Rect {
            left: 0.0,
            top: 0.0,
            right: 25.0,
            bottom: 50.0,
        };
        let plain = place(area, &found, false);
        assert_eq!((plain.left, plain.right, plain.bottom), (0.0, 0.25, 1.0));
        let mirrored = place(area, &found, true);
        assert_eq!((mirrored.left, mirrored.right), (0.75, 1.0));
    }
}
