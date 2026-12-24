//! Opens and closes cameras.

use leptos::prelude::window;
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::JsFuture;
use web_sys::{
    MediaDeviceInfo, MediaDeviceKind, MediaDevices, MediaStream, MediaStreamConstraints,
    MediaStreamTrack, MediaTrackConstraints,
};

#[wasm_bindgen]
extern "C" {
    /// web-sys doesn't know `getSettings` yet.
    #[wasm_bindgen(extends = MediaStreamTrack)]
    type Track;

    #[wasm_bindgen(method, js_name = getSettings)]
    fn settings(this: &Track) -> JsValue;
}

#[derive(Clone, PartialEq)]
pub struct Camera {
    pub id: String,
    pub name: String,
}

fn devices() -> Result<MediaDevices, String> {
    // In a webview without camera support, the property doesn't exist.
    let navigator = window().navigator();
    let devices = js_sys::Reflect::get(&navigator, &"mediaDevices".into()).unwrap_or_default();
    devices
        .dyn_into()
        .map_err(|_| "Cameras aren't supported here.".into())
}

/// Opens the camera with this id, or else the one the system prefers.
pub async fn open(id: Option<&str>) -> Result<MediaStream, String> {
    let video = MediaTrackConstraints::new();
    // "Ideal" rather than required, so that every camera is good enough.
    let ideal = |value: JsValue| {
        let object = js_sys::Object::new();
        let _ = js_sys::Reflect::set(&object, &"ideal".into(), &value);
        JsValue::from(object)
    };
    video.set_width(&ideal(1280.into()));
    video.set_height(&ideal(720.into()));
    if let Some(id) = id {
        video.set_device_id(&ideal(id.into()));
    }
    let wishes = MediaStreamConstraints::new();
    wishes.set_audio_bool(false);
    wishes.set_video_media_track_constraints(&video);

    let promise = devices()?
        .get_user_media_with_constraints(&wishes)
        .map_err(explain)?;
    let stream = JsFuture::from(promise).await.map_err(explain)?;
    Ok(stream.unchecked_into())
}

/// Names are only known once a camera has been opened.
pub async fn list() -> Vec<Camera> {
    let Some(promise) = devices().ok().and_then(|d| d.enumerate_devices().ok()) else {
        return Vec::new();
    };
    let Ok(found) = JsFuture::from(promise).await else {
        return Vec::new();
    };
    js_sys::Array::from(&found)
        .iter()
        .map(|device| device.unchecked_into::<MediaDeviceInfo>())
        .filter(|device| device.kind() == MediaDeviceKind::Videoinput)
        .enumerate()
        .map(|(i, device)| Camera {
            id: device.device_id(),
            name: match device.label() {
                name if name.is_empty() => format!("Camera {}", i + 1),
                name => name,
            },
        })
        .collect()
}

/// The id of the camera that a stream comes from.
pub fn id_of(stream: &MediaStream) -> Option<String> {
    let track: Track = tracks(stream).next()?.unchecked_into();
    js_sys::Reflect::get(&track.settings(), &"deviceId".into())
        .ok()?
        .as_string()
}

/// Also turns off the light next to the camera.
pub fn close(stream: &MediaStream) {
    tracks(stream).for_each(|track| track.stop());
}

pub fn tracks(stream: &MediaStream) -> impl Iterator<Item = MediaStreamTrack> {
    stream
        .get_video_tracks()
        .iter()
        .map(|track| track.unchecked_into::<MediaStreamTrack>())
        .collect::<Vec<_>>()
        .into_iter()
}

fn explain(error: JsValue) -> String {
    let name = error.dyn_ref::<web_sys::DomException>().map(|e| e.name());
    match name.as_deref() {
        Some("NotFoundError" | "OverconstrainedError") => {
            "No camera found. Connect one and try again.".into()
        }
        Some("NotAllowedError" | "SecurityError") => {
            "boxcam isn't allowed to use the camera. Allow it in the privacy settings of your system."
                .into()
        }
        Some("NotReadableError" | "AbortError") => {
            "The camera is busy. Close other apps that use it and try again.".into()
        }
        _ => format!("The camera didn't open: {}", crate::ipc::describe(error)),
    }
}
