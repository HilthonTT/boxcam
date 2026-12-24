//! Draws the boxes and their labels on top of the picture.

use boxcam_core::Rect;
use boxcam_core::labels::{COCO, color_for};
use leptos::prelude::window;
use wasm_bindgen::JsValue;
use web_sys::{CanvasRenderingContext2d, HtmlCanvasElement};

use super::tracks::Track;
use super::{Picture, context, resize};
use crate::settings::Values;

/// Everything that decides what the boxes look like.
#[derive(Clone)]
pub struct Scene {
    pub tracks: Vec<Track>,
    /// The kind of object to single out, if any.
    pub only: Option<usize>,
    pub look: Values,
}

impl Scene {
    /// Where the box of an object is drawn.
    fn place(&self, track: &Track) -> Rect {
        if self.look.mirrored {
            mirror(track.area)
        } else {
            track.area
        }
    }
}

/// Draws on a canvas that covers the picture and is as sharp as the screen.
pub fn draw(canvas: &HtmlCanvasElement, picture: &Picture, scene: &Scene) -> Result<(), JsValue> {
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
    boxes(&context, width, height, density, scene)
}

/// The picture with its boxes, in the resolution of the picture.
pub fn compose(
    canvas: &HtmlCanvasElement,
    picture: &Picture,
    scene: &Scene,
) -> Result<(), JsValue> {
    let Some((width, height)) = picture.size() else {
        return Ok(());
    };
    resize(canvas, width, height);
    let context = context(canvas)?;
    context.save();
    if scene.look.mirrored {
        context.translate(width, 0.0)?;
        context.scale(-1.0, 1.0)?;
    }
    picture.draw(&context, width, height)?;
    context.restore();

    let unit = (width.max(height) / 1100.0).max(0.6);
    boxes(&context, width, height, unit, scene)
}

/// `unit` is how many pixels of the canvas look like one on the screen.
fn boxes(
    context: &CanvasRenderingContext2d,
    width: f64,
    height: f64,
    unit: f64,
    scene: &Scene,
) -> Result<(), JsValue> {
    context.set_font(&format!("600 {}px Archivo, sans-serif", 13.5 * unit));
    context.set_text_baseline("middle");

    for track in &scene.tracks {
        let singled_out = scene.only.is_none_or(|class| class == track.class);
        let dim = if singled_out { 1.0 } else { 0.25 };
        context.set_global_alpha(f64::from(track.strength) * dim);

        let area = scene.place(track);
        let (left, right) = (f64::from(area.left) * width, f64::from(area.right) * width);
        let (top, bottom) = (
            f64::from(area.top) * height,
            f64::from(area.bottom) * height,
        );
        let [r, g, b] = color_for(track.class);
        let color = format!("rgb({r} {g} {b})");

        // A thin line all around, and strong corners like in a viewfinder.
        context.set_stroke_style_str(&format!("rgb({r} {g} {b} / 0.45)"));
        context.set_line_width(unit);
        context.stroke_rect(left, top, right - left, bottom - top);
        corners(context, [left, top, right, bottom], unit);
        // A dark edge keeps them visible on a bright picture.
        context.set_stroke_style_str("rgb(0 0 0 / 0.45)");
        context.set_line_width(5.5 * unit);
        context.stroke();
        context.set_stroke_style_str(&color);
        context.set_line_width(3.5 * unit);
        context.stroke();
    }

    // The labels go on top of all boxes.
    let mut taken: Vec<[f64; 4]> = Vec::new();
    for track in &scene.tracks {
        if scene.only.is_some_and(|class| class != track.class) {
            continue;
        }
        context.set_global_alpha(f64::from(track.strength));
        let area = scene.place(track);
        let (left, top) = (f64::from(area.left) * width, f64::from(area.top) * height);
        let [r, g, b] = color_for(track.class);
        let name = COCO[track.class];
        let label = if scene.look.show_confidence {
            format!("{name} {:.0}%", track.confidence * 100.0)
        } else {
            name.to_string()
        };
        let label_width = context.measure_text(&label)?.width() + 14.0 * unit;
        let label_height = 23.0 * unit;
        // Above the box if there is room, and always inside the picture.
        let x = left.min(width - label_width).max(0.0);
        let above = top - label_height - 5.0 * unit;
        let mut y = if above >= 0.0 {
            above
        } else {
            top + 5.0 * unit
        };
        // Below the labels that are already there.
        while let Some(other) = taken.iter().find(|other| {
            x < other[2]
                && other[0] < x + label_width
                && y < other[3]
                && other[1] < y + label_height
        }) {
            y = other[3] + unit;
        }
        taken.push([x, y, x + label_width, y + label_height]);
        context.begin_path();
        context.round_rect_with_f64(x, y, label_width, label_height, 3.0 * unit)?;
        context.set_fill_style_str(&format!("rgb({r} {g} {b})"));
        context.fill();
        context.set_fill_style_str("#141312");
        context.fill_text(&label, x + 7.0 * unit, y + label_height / 2.0 + 0.5 * unit)?;
    }
    context.set_global_alpha(1.0);
    Ok(())
}

fn corners(context: &CanvasRenderingContext2d, [left, top, right, bottom]: [f64; 4], unit: f64) {
    let shortest = (right - left).min(bottom - top);
    let length = (shortest * 0.25).min(26.0 * unit);
    context.begin_path();
    for (x, y, dx, dy) in [
        (left, top, length, length),
        (right, top, -length, length),
        (right, bottom, -length, -length),
        (left, bottom, length, -length),
    ] {
        context.move_to(x, y + dy);
        context.line_to(x, y);
        context.line_to(x + dx, y);
    }
}

fn mirror(area: Rect) -> Rect {
    Rect {
        left: 1.0 - area.right,
        right: 1.0 - area.left,
        ..area
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mirroring_swaps_left_and_right() {
        let area = Rect {
            left: 0.0,
            top: 0.25,
            right: 0.25,
            bottom: 1.0,
        };
        let mirrored = mirror(area);
        assert_eq!((mirrored.left, mirrored.right), (0.75, 1.0));
        assert_eq!((mirrored.top, mirrored.bottom), (0.25, 1.0));
    }
}
