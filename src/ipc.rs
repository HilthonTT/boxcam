//! Typed wrappers around Tauri's `invoke()`.

use boxcam_core::messages::{Capture, ModelStatus, Network, Report, headers};
use js_sys::{Object, Reflect, Uint8Array};
use serde::de::DeserializeOwned;
use wasm_bindgen::prelude::*;

use crate::media::frame::Frame;

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = ["window", "__TAURI__", "core"], catch)]
    async fn invoke(
        command: &str,
        arguments: JsValue,
        options: JsValue,
    ) -> Result<JsValue, JsValue>;

    /// Turns a path into an address that the interface can show.
    #[wasm_bindgen(js_namespace = ["window", "__TAURI__", "core"], js_name = convertFileSrc)]
    pub fn address_of(path: &str) -> String;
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
pub async fn detect(
    frame: &Frame,
    network: Network,
    input_size: u32,
    min_confidence: f32,
) -> Result<Report, String> {
    let text = |value: String| JsValue::from(value);
    let headers = object(&[
        (headers::WIDTH, text(frame.width.to_string())),
        (headers::HEIGHT, text(frame.height.to_string())),
        (headers::NETWORK, text(network.letter().to_string())),
        (headers::INPUT_SIZE, text(input_size.to_string())),
        (headers::MIN_CONFIDENCE, text(min_confidence.to_string())),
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

pub async fn list_captures() -> Result<Vec<Capture>, String> {
    call("list_captures", object(&[]), JsValue::UNDEFINED).await
}

async fn with_capture(command: &str, path: &str) -> Result<(), String> {
    call(
        command,
        object(&[("path", path.into())]),
        JsValue::UNDEFINED,
    )
    .await
}

pub async fn delete_capture(path: &str) -> Result<(), String> {
    with_capture("delete_capture", path).await
}

pub async fn open_capture(path: &str) -> Result<(), String> {
    with_capture("open_capture", path).await
}

pub async fn reveal_capture(path: &str) -> Result<(), String> {
    with_capture("reveal_capture", path).await
}
