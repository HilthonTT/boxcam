// Prevents an extra console window on Windows in release.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;
#[cfg(target_os = "linux")]
mod linux;
mod model;

use tauri::webview::{PermissionKind, PermissionResponse};
use tauri::{AppHandle, Manager};

fn main() {
    #[cfg(target_os = "linux")]
    linux::prepare_rendering();

    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_notification::init())
        .manage(model::LoadedModels::default())
        .manage(commands::captures::Recording::default())
        // The interface only asks for the camera once someone turns it on there,
        // so a second question from the webview would add nothing.
        .on_permission_request(|_, kind| match kind {
            PermissionKind::Camera => PermissionResponse::Allow,
            _ => PermissionResponse::Deny,
        })
        .setup(|app| {
            #[cfg(target_os = "linux")]
            linux::enable_camera(app)?;
            show_pictures(app.handle())?;
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::detection::load_model,
            commands::detection::detect,
            commands::captures::save_photo,
            commands::captures::start_recording,
            commands::captures::write_recording,
            commands::captures::finish_recording,
            commands::captures::list_captures,
            commands::captures::delete_capture,
            commands::captures::open_capture,
            commands::captures::reveal_capture,
            commands::history::add_sighting,
            commands::history::update_sighting,
            commands::history::history_days,
            commands::history::history_of,
            commands::history::find_sightings,
            commands::history::forget_history,
            commands::alerts::notify,
        ])
        .run(tauri::generate_context!())
        .expect("failed to run boxcam");
}

/// Lets the interface show pictures from boxcam's own folders, and no others.
fn show_pictures(app: &AppHandle) -> Result<(), Box<dyn std::error::Error>> {
    let folders = [
        commands::captures::photos(app)?,
        commands::history::folder(app)?,
    ];
    for folder in folders {
        app.asset_protocol_scope().allow_directory(folder, true)?;
    }
    Ok(())
}
