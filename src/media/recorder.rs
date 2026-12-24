//! Saves what is on the screen: one picture, or a video with the boxes in it.

use std::cell::Cell;
use std::rc::Rc;

use futures::StreamExt;
use futures::channel::{mpsc, oneshot};
use js_sys::Uint8Array;
use leptos::prelude::window;
use leptos::task::spawn_local;
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::JsFuture;
use web_sys::{Blob, BlobEvent, HtmlCanvasElement, MediaRecorder, MediaRecorderOptions};

use super::overlay::{Scene, compose};
use super::{Picture, camera, context, new_canvas, next_repaint};
use crate::ipc;

const FRAMES_PER_SECOND: f64 = 30.0;
/// How often a piece of the recording is written to disk, in milliseconds.
const PIECE: i32 = 1000;

/// How big the longest side of a picture in the history is.
const SNAPSHOT: f64 = 720.0;

/// Small enough to show next to the controls, as a data URL.
fn preview(canvas: &HtmlCanvasElement) -> Result<String, JsValue> {
    shrink(canvas, 160.0)?.to_data_url_with_type("image/jpeg")
}

fn shrink(canvas: &HtmlCanvasElement, longest: f64) -> Result<HtmlCanvasElement, JsValue> {
    let (width, height) = (f64::from(canvas.width()), f64::from(canvas.height()));
    let scale = (longest / width.max(height).max(1.0)).min(1.0);
    let (width, height) = (width * scale, height * scale);
    let small = new_canvas();
    super::resize(&small, width, height);
    context(&small)?
        .draw_image_with_html_canvas_element_and_dw_and_dh(canvas, 0.0, 0.0, width, height)?;
    Ok(small)
}

/// Saves the picture with its boxes, and returns a small version of it.
pub async fn save_photo(picture: &Picture, scene: &Scene) -> Result<String, String> {
    let canvas = new_canvas();
    compose(&canvas, picture, scene).map_err(ipc::describe)?;
    ipc::save_photo(jpeg(&canvas, 0.92).await?).await?;
    preview(&canvas).map_err(ipc::describe)
}

/// The picture with its boxes for the history, as a JPEG.
pub async fn snapshot(picture: &Picture, scene: &Scene) -> Result<Uint8Array, String> {
    let canvas = new_canvas();
    compose(&canvas, picture, scene).map_err(ipc::describe)?;
    jpeg(&shrink(&canvas, SNAPSHOT).map_err(ipc::describe)?, 0.8).await
}

async fn jpeg(canvas: &HtmlCanvasElement, quality: f64) -> Result<Uint8Array, String> {
    let (done, blob) = oneshot::channel();
    let callback = Closure::once_into_js(move |blob: Option<Blob>| {
        // Fails only if nobody is waiting any more.
        let _ = done.send(blob);
    });
    canvas
        .to_blob_with_type_and_encoder_options(
            callback.unchecked_ref(),
            "image/jpeg",
            &JsValue::from(quality),
        )
        .map_err(ipc::describe)?;
    let blob = blob.await.ok().flatten().ok_or("The photo is empty")?;
    bytes(&blob).await
}

async fn bytes(blob: &Blob) -> Result<Uint8Array, String> {
    let buffer = JsFuture::from(blob.array_buffer())
        .await
        .map_err(ipc::describe)?;
    Ok(Uint8Array::new(&buffer))
}

/// The best kind of video that this webview can make, and its file extension.
fn format() -> Option<(&'static str, &'static str)> {
    let exists = js_sys::Reflect::has(&window(), &"MediaRecorder".into()).unwrap_or(false);
    [
        ("video/webm;codecs=vp9", "webm"),
        ("video/webm;codecs=vp8", "webm"),
        ("video/webm", "webm"),
        ("video/mp4", "mp4"),
    ]
    .into_iter()
    .find(|(kind, _)| exists && MediaRecorder::is_type_supported(kind))
}

pub fn is_supported() -> bool {
    format().is_some()
}

/// A recording in progress. Dropping it ends and keeps the recording.
pub struct Recorder {
    recorder: MediaRecorder,
    canvas: HtmlCanvasElement,
    active: Rc<Cell<bool>>,
    saved: Option<oneshot::Receiver<Result<(), String>>>,
}

impl Recorder {
    /// `current` gives the newest scene, for every frame of the video.
    pub async fn start(
        picture: Picture,
        current: impl Fn() -> Option<Scene> + 'static,
    ) -> Result<Self, String> {
        let (kind, extension) = format().ok_or("Recording isn't supported here.")?;
        let canvas = new_canvas();
        if let Some(scene) = current() {
            compose(&canvas, &picture, &scene).map_err(ipc::describe)?;
        }
        let recorder = new_recorder(&canvas, kind).map_err(ipc::describe)?;
        ipc::start_recording(extension).await?;

        // The pieces must be written in order, so one task writes all of them.
        let (pieces, received) = mpsc::unbounded::<Blob>();
        let (done, saved) = oneshot::channel();
        spawn_local(async move {
            // Fails only if nobody is waiting any more.
            let _ = done.send(write(received).await);
        });
        let last = pieces.clone();
        let on_piece = Closure::<dyn FnMut(BlobEvent)>::new(move |event: BlobEvent| {
            if let Some(piece) = event.data().filter(|piece| piece.size() > 0.0) {
                let _ = pieces.unbounded_send(piece);
            }
        });
        let on_stop = Closure::<dyn FnMut()>::new(move || last.close_channel());
        // JavaScript frees these together with the recorder.
        recorder.set_ondataavailable(Some(on_piece.into_js_value().unchecked_ref()));
        recorder.set_onstop(Some(on_stop.into_js_value().unchecked_ref()));
        recorder
            .start_with_time_slice(PIECE)
            .map_err(ipc::describe)?;

        let active = Rc::new(Cell::new(true));
        let still_active = active.clone();
        let drawn = canvas.clone();
        spawn_local(async move {
            while still_active.get() {
                next_repaint().await;
                let Some(scene) = current() else {
                    break;
                };
                if compose(&drawn, &picture, &scene).is_err() {
                    break;
                }
            }
        });
        Ok(Self {
            recorder,
            canvas,
            active,
            saved: Some(saved),
        })
    }

    /// Ends the recording, and returns its last frame once everything is written.
    pub async fn finish(mut self) -> Result<String, String> {
        let saved = self.saved.take();
        let preview = preview(&self.canvas).unwrap_or_default();
        drop(self);
        let stopped = || Err("it stopped too early".into());
        match saved {
            Some(saved) => saved.await.unwrap_or_else(|_| stopped())?,
            None => stopped()?,
        }
        Ok(preview)
    }
}

impl Drop for Recorder {
    fn drop(&mut self) {
        self.active.set(false);
        // Fails only if it has already stopped by itself.
        let _ = self.recorder.stop();
        camera::close(&self.recorder.stream());
    }
}

fn new_recorder(canvas: &HtmlCanvasElement, kind: &str) -> Result<MediaRecorder, JsValue> {
    let stream = canvas.capture_stream_with_frame_request_rate(FRAMES_PER_SECOND)?;
    let options = MediaRecorderOptions::new();
    options.set_mime_type(kind);
    options.set_video_bits_per_second(6_000_000);
    MediaRecorder::new_with_media_stream_and_media_recorder_options(&stream, &options)
}

async fn write(mut pieces: mpsc::UnboundedReceiver<Blob>) -> Result<(), String> {
    let mut problem = None;
    while let Some(piece) = pieces.next().await {
        if problem.is_none() {
            let written = async { ipc::write_recording(bytes(&piece).await?).await };
            problem = written.await.err();
        }
    }
    ipc::finish_recording().await?;
    problem.map_or(Ok(()), Err)
}
