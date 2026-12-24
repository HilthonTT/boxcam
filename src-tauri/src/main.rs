// Prevents an extra console window on Windows in release.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;
#[cfg(target_os = "linux")]
mod linux;
mod model;

use tauri::webview::{PermissionKind, PermissionResponse};

fn main() {
    #[cfg(target_os = "linux")]
    linux::prepare_rendering();

    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .manage(model::LoadedModels::default())
        .manage(commands::captures::Recording::default())
        .manage(commands::captures::LastCapture::default())
        // The interface only asks for the camera once "Open camera" was clicked,
        // so a second question from the webview would add nothing.
        .on_permission_request(|_, kind| match kind {
            PermissionKind::Camera => PermissionResponse::Allow,
            _ => PermissionResponse::Deny,
        })
        .setup(|_app| {
            #[cfg(target_os = "linux")]
            linux::enable_camera(_app)?;
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::detection::load_model,
            commands::detection::detect,
            commands::captures::save_photo,
            commands::captures::start_recording,
            commands::captures::write_recording,
            commands::captures::finish_recording,
            commands::captures::show_last_capture,
        ])
        .run(tauri::generate_context!())
        .expect("failed to run boxcam");
}
