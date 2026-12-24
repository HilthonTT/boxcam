//! Everything between the camera and the screen.

pub mod camera;
pub mod frame;
pub mod overlay;
pub mod recorder;
pub mod tracks;
pub mod watcher;

use leptos::prelude::document;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;
use web_sys::{CanvasRenderingContext2d, HtmlCanvasElement, HtmlImageElement, HtmlVideoElement};

/// Something with pixels: the camera or a photo.
#[derive(Clone)]
pub enum Picture {
    Video(HtmlVideoElement),
    Photo(HtmlImageElement),
}

impl Picture {
    /// Width and height in pixels, or nothing while it is still loading.
    pub fn size(&self) -> Option<(f64, f64)> {
        let (width, height) = match self {
            Self::Video(video) => (video.video_width(), video.video_height()),
            Self::Photo(photo) => (photo.natural_width(), photo.natural_height()),
        };
        (width > 0 && height > 0).then_some((width.into(), height.into()))
    }

    /// The room it has on the screen.
    fn room(&self) -> (f64, f64) {
        let element: &web_sys::Element = match self {
            Self::Video(video) => video,
            Self::Photo(photo) => photo,
        };
        (
            element.client_width().into(),
            element.client_height().into(),
        )
    }

    pub fn draw(
        &self,
        context: &CanvasRenderingContext2d,
        width: f64,
        height: f64,
    ) -> Result<(), JsValue> {
        match self {
            Self::Video(video) => context
                .draw_image_with_html_video_element_and_dw_and_dh(video, 0.0, 0.0, width, height),
            Self::Photo(photo) => context
                .draw_image_with_html_image_element_and_dw_and_dh(photo, 0.0, 0.0, width, height),
        }
    }
}

/// A canvas that isn't on the screen.
pub fn new_canvas() -> HtmlCanvasElement {
    document()
        .create_element("canvas")
        .expect("canvas is a valid name")
        .unchecked_into()
}

pub fn context(canvas: &HtmlCanvasElement) -> Result<CanvasRenderingContext2d, JsValue> {
    Ok(canvas
        .get_context("2d")?
        .ok_or("the canvas can't be drawn on")?
        .unchecked_into())
}

/// Changing the size also wipes the canvas, so only do so if it is different.
pub fn resize(canvas: &HtmlCanvasElement, width: f64, height: f64) {
    let (width, height) = (width.round() as u32, height.round() as u32);
    if (canvas.width(), canvas.height()) != (width, height) {
        canvas.set_width(width);
        canvas.set_height(height);
    }
}

/// Resolves when the screen is about to be drawn again. While the window is
/// hidden that doesn't happen, so then it is about twice per second: enough to
/// notice who comes by.
pub async fn next_repaint() {
    let promise = js_sys::Promise::new(&mut |resolve, _| {
        let window = leptos::prelude::window();
        // Whichever is first. Without a window, there is nothing to wait for.
        let _ = window.request_animation_frame(&resolve);
        let _ = window.set_timeout_with_callback_and_timeout_and_arguments_0(&resolve, 500);
    });
    let _ = JsFuture::from(promise).await;
}
