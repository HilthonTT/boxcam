use super::{Result, readable};
use tauri::AppHandle;
use tauri_plugin_notification::NotificationExt;

/// Shows a notification of the system, also when boxcam isn't on the screen.
#[tauri::command]
pub async fn notify(app: AppHandle, title: String, text: String) -> Result<()> {
    app.notification()
        .builder()
        .title(title)
        .body(text)
        .show()
        .map_err(readable)
}
