//! Copies pictures out of the camera, for the network to look at.

use wasm_bindgen::{JsCast, JsValue};
use web_sys::{CanvasRenderingContext2d, HtmlCanvasElement};

use super::{Picture, new_canvas, resize};

pub struct Frame {
    pub width: u32,
    pub height: u32,
    /// Red, green, blue and alpha of every pixel.
    pub pixels: Vec<u8>,
}

/// Keeps its canvas, so that it isn't made again for every frame.
pub struct Grabber {
    canvas: HtmlCanvasElement,
    context: CanvasRenderingContext2d,
}

impl Grabber {
    pub fn new() -> Result<Self, JsValue> {
        let canvas = new_canvas();
        // Keeps the canvas in ordinary memory, where it can be read quickly.
        let options = js_sys::Object::new();
        js_sys::Reflect::set(&options, &"willReadFrequently".into(), &true.into())?;
        let context = canvas
            .get_context_with_context_options("2d", &options)?
            .ok_or("the canvas can't be drawn on")?
            .unchecked_into();
        Ok(Self { canvas, context })
    }

    /// The picture as it is now, with a longest side of at most `size` pixels:
    /// the network wouldn't look at more. Nothing if it is still loading.
    pub fn grab(&self, picture: &Picture, size: u32) -> Result<Option<Frame>, JsValue> {
        let Some((width, height)) = picture.size() else {
            return Ok(None);
        };
        let (width, height) = fit(width, height, size.into());
        resize(&self.canvas, width, height);
        picture.draw(&self.context, width, height)?;
        let image = self.context.get_image_data(0.0, 0.0, width, height)?;
        Ok(Some(Frame {
            width: image.width(),
            height: image.height(),
            pixels: image.data().0,
        }))
    }
}

/// Shrinks a size, never enlarges it.
fn fit(width: f64, height: f64, longest: f64) -> (f64, f64) {
    let scale = (longest / width.max(height)).min(1.0);
    (
        (width * scale).round().max(1.0),
        (height * scale).round().max(1.0),
    )
}

#[cfg(test)]
mod tests {
    use super::fit;

    #[test]
    fn frames_are_only_ever_shrunk() {
        assert_eq!(fit(1280.0, 720.0, 640.0), (640.0, 360.0));
        assert_eq!(fit(720.0, 1280.0, 640.0), (360.0, 640.0));
        assert_eq!(fit(320.0, 240.0, 640.0), (320.0, 240.0));
        assert_eq!(fit(5000.0, 1.0, 640.0), (640.0, 1.0));
    }
}
