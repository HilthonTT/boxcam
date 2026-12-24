//! Typed wrappers around Tauri's `invoke()`.

use boxcam_core::messages::{ModelStatus, Network, Report, headers};
use js_sys::{Object, Reflect, Uint8Array};
use serde::de::DeserializeOwned;
use wasm_bindgen::prelude::*;

use crate::media::frame::Frame;
use crate::settings::Values;

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = ["window", "__TAURI__", "core"], catch)]
    async fn invoke(
        command: &str,
        arguments: JsValue,
        options: JsValue,
    ) -> Result<JsValue, JsValue>;
}

/// A readable text for anything that JavaScript can throw.
pub fn describe(error: JsValue) -> String {
    error
        .as_string()
        .or_else(|| Reflect::get(&error, &"message".into()).ok()?.as_string())
        .unwrap_or_else(|| format!("{error:?}"))
}

fn object(entries: &[(&str, JsValue)]) -> JsValue {
    let object = Object::new();
    for (key, value) in entries {
        Reflect::set(&object, &(*key).into(), value).expect("a plain object can be changed");
    }
    object.into()
}

async fn call<R: DeserializeOwned>(
    command: &str,
    arguments: JsValue,
    options: JsValue,
) -> Result<R, String> {
    let answer = invoke(command, arguments, options)
        .await
        .map_err(describe)?;
    serde_wasm_bindgen::from_value(answer).map_err(|e| e.to_string())
}

pub async fn load_model() -> Result<ModelStatus, String> {
    call("load_model", object(&[]), JsValue::UNDEFINED).await
}

/// The pixels are sent as they are, because turning them into JSON would take
/// longer than detecting what is in them.
pub async fn detect(frame: &Frame, settings: Values) -> Result<Report, String> {
    let text = |value: String| JsValue::from(value);
    let headers = object(&[
        (headers::WIDTH, text(frame.width.to_string())),
        (headers::HEIGHT, text(frame.height.to_string())),
        // There is no choice in the interface yet.
        (headers::NETWORK, text(Network::Nano.letter().to_string())),
        (headers::INPUT_SIZE, text(settings.input_size.to_string())),
        (
            headers::MIN_CONFIDENCE,
            text(settings.min_confidence.to_string()),
        ),
    ]);
    let pixels = Uint8Array::from(frame.pixels.as_slice());
    call("detect", pixels.into(), object(&[("headers", headers)])).await
}

pub async fn save_photo(jpeg: Uint8Array) -> Result<(), String> {
    call("save_photo", jpeg.into(), JsValue::UNDEFINED).await
}

pub async fn start_recording(extension: &str) -> Result<(), String> {
    let arguments = object(&[("extension", extension.into())]);
    call("start_recording", arguments, JsValue::UNDEFINED).await
}

pub async fn write_recording(piece: Uint8Array) -> Result<(), String> {
    call("write_recording", piece.into(), JsValue::UNDEFINED).await
}

pub async fn finish_recording() -> Result<(), String> {
    call("finish_recording", object(&[]), JsValue::UNDEFINED).await
}

pub async fn set_fullscreen(on: bool) -> Result<(), String> {
    let arguments = object(&[("label", "main".into()), ("value", on.into())]);
    call(
        "plugin:window|set_fullscreen",
        arguments,
        JsValue::UNDEFINED,
    )
    .await
}

/// Opens the folder with the newest photo or recording.
pub async fn show_last_capture() -> Result<(), String> {
    call("show_last_capture", object(&[]), JsValue::UNDEFINED).await
}
