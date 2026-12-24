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

use super::overlay::{Found, compose};
use super::{Picture, camera, new_canvas, next_repaint};
use crate::ipc;
use crate::settings::Values;

const FRAMES_PER_SECOND: f64 = 30.0;
/// How often a piece of the recording is written to disk, in milliseconds.
const PIECE: i32 = 1000;

/// Saves the picture with its boxes, and returns where.
pub async fn save_photo(picture: &Picture, found: &Found, look: Values) -> Result<String, String> {
    let canvas = new_canvas();
    compose(&canvas, picture, found, look).map_err(ipc::describe)?;
    let (done, blob) = oneshot::channel();
    let callback = Closure::once_into_js(move |blob: Option<Blob>| {
        // Fails only if nobody is waiting any more.
        let _ = done.send(blob);
    });
    canvas
        .to_blob_with_type_and_encoder_options(
            callback.unchecked_ref(),
            "image/jpeg",
            &JsValue::from(0.92),
        )
        .map_err(ipc::describe)?;
    let blob = blob.await.ok().flatten().ok_or("The photo is empty")?;
    ipc::save_photo(bytes(&blob).await?).await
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
    active: Rc<Cell<bool>>,
    saved: Option<oneshot::Receiver<Result<String, String>>>,
}

impl Recorder {
    /// `current` gives the newest boxes, for every frame of the video.
    pub async fn start(
        picture: Picture,
        current: impl Fn() -> Option<(Found, Values)> + 'static,
    ) -> Result<Self, String> {
        let (kind, extension) = format().ok_or("Recording isn't supported here.")?;
        let canvas = new_canvas();
        if let Some((found, look)) = current() {
            compose(&canvas, &picture, &found, look).map_err(ipc::describe)?;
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
        spawn_local(async move {
            while still_active.get() {
                next_repaint().await;
                let Some((found, look)) = current() else {
                    break;
                };
                if compose(&canvas, &picture, &found, look).is_err() {
                    break;
                }
            }
        });
        Ok(Self {
            recorder,
            active,
            saved: Some(saved),
        })
    }

    /// Ends the recording and returns where it is, once everything is written.
    pub async fn finish(mut self) -> Result<String, String> {
        let saved = self.saved.take();
        drop(self);
        match saved {
            Some(saved) => saved
                .await
                .unwrap_or_else(|_| Err("Recording stopped".into())),
            None => Err("Recording stopped".into()),
        }
    }
}

impl Drop for Recorder {
    fn drop(&mut self) {
        self.active.set(false);
        // Fails only if it has already stopped by itself.
        let _ = self.recorder.stop();
        if let Some(stream) = Some(self.recorder.stream()) {
            camera::close(&stream);
        }
    }
}

fn new_recorder(canvas: &HtmlCanvasElement, kind: &str) -> Result<MediaRecorder, JsValue> {
    let stream = canvas.capture_stream_with_frame_request_rate(FRAMES_PER_SECOND)?;
    let options = MediaRecorderOptions::new();
    options.set_mime_type(kind);
    options.set_video_bits_per_second(6_000_000);
    MediaRecorder::new_with_media_stream_and_media_recorder_options(&stream, &options)
}

async fn write(mut pieces: mpsc::UnboundedReceiver<Blob>) -> Result<String, String> {
    let mut problem = None;
    while let Some(piece) = pieces.next().await {
        if problem.is_none() {
            let written = async { ipc::write_recording(bytes(&piece).await?).await };
            problem = written.await.err();
        }
    }
    let path = ipc::finish_recording().await?;
    problem.map_or(Ok(path), Err)
}
