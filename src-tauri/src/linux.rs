//! Things that only WebKitGTK, the webview on Linux, needs.

use tauri::{App, Manager};
use webkit2gtk::{SettingsExt, WebViewExt};

/// WebKitGTK's graphics code can hang on WSL, so use the processor there.
pub fn prepare_rendering() {
    let is_wsl = std::fs::read_to_string("/proc/sys/kernel/osrelease")
        .is_ok_and(|release| release.to_lowercase().contains("microsoft"));
    if !is_wsl {
        return;
    }
    for key in [
        "LIBGL_ALWAYS_SOFTWARE",
        "WEBKIT_DISABLE_DMABUF_RENDERER",
        "WEBKIT_DISABLE_COMPOSITING_MODE",
    ] {
        if std::env::var_os(key).is_none() {
            // SAFETY: runs first thing in `main`, before any other thread exists.
            unsafe { std::env::set_var(key, "1") };
        }
    }
}

/// Cameras are switched off in WebKitGTK unless an app asks for them.
pub fn enable_camera(app: &App) -> tauri::Result<()> {
    let Some(window) = app.get_webview_window("main") else {
        return Ok(());
    };
    window.with_webview(|webview| {
        let Some(settings) = WebViewExt::settings(&webview.inner()) else {
            return;
        };
        settings.set_enable_media_stream(true);
        // For development on machines without a camera, such as WSL.
        if cfg!(debug_assertions) && std::env::var_os("BOXCAM_FAKE_CAMERA").is_some() {
            settings.set_enable_mock_capture_devices(true);
        }
    })
}
