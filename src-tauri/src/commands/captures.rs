//! Saves photos and recordings in the user's own folders.

use super::{Result, readable};
use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};
use tauri::ipc::{InvokeBody, Request};
use tauri::{AppHandle, Manager, State};
use tauri_plugin_opener::OpenerExt;

/// In bytes. Even a single frame takes more than this.
const SMALLEST_RECORDING: u64 = 2048;

/// The recording that is being made. It arrives in pieces, so a long one never
/// has to fit in memory and a crash loses only the last second.
#[derive(Default)]
pub struct Recording(Mutex<Option<(File, PathBuf)>>);

/// The newest photo or recording, so that it can be shown in its folder.
#[derive(Default)]
pub struct LastCapture(Mutex<Option<PathBuf>>);

impl LastCapture {
    fn set(&self, path: PathBuf) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = Some(path);
    }
}

#[tauri::command]
pub async fn show_last_capture(app: AppHandle, last: State<'_, LastCapture>) -> Result<()> {
    let path = last
        .0
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone();
    let path = path.ok_or("Nothing was saved yet")?;
    app.opener()
        .reveal_item_in_dir(&path)
        .map_err(|_| format!("The folder didn't open. The file is {}", path.display()))
}

#[tauri::command]
pub async fn save_photo(
    app: AppHandle,
    request: Request<'_>,
    last: State<'_, LastCapture>,
) -> Result<String> {
    let bytes = body(&request)?;
    let pictures = app.path().picture_dir();
    let folder = or_in_home(&app, pictures, "Pictures")?;
    let (mut file, path) = create(&folder.join("boxcam"), "jpg")?;
    file.write_all(bytes).map_err(readable)?;
    let saved = path.display().to_string();
    last.set(path);
    Ok(saved)
}

#[tauri::command]
pub async fn start_recording(
    app: AppHandle,
    recording: State<'_, Recording>,
    extension: String,
) -> Result<()> {
    if !["webm", "mp4"].contains(&extension.as_str()) {
        return Err(format!("Cannot record .{extension} files"));
    }
    let folder = or_in_home(&app, app.path().video_dir(), "Videos")?;
    let new = create(&folder.join("boxcam"), &extension)?;
    *recording.0.lock().unwrap_or_else(PoisonError::into_inner) = Some(new);
    Ok(())
}

#[tauri::command]
pub async fn write_recording(request: Request<'_>, recording: State<'_, Recording>) -> Result<()> {
    let bytes = body(&request)?;
    let mut recording = recording.0.lock().unwrap_or_else(PoisonError::into_inner);
    let (file, _) = recording.as_mut().ok_or("No recording was started")?;
    file.write_all(bytes).map_err(readable)
}

/// Returns where the recording is.
#[tauri::command]
pub async fn finish_recording(
    recording: State<'_, Recording>,
    last: State<'_, LastCapture>,
) -> Result<String> {
    let mut recording = recording.0.lock().unwrap_or_else(PoisonError::into_inner);
    let (file, path) = recording.take().ok_or("No recording was started")?;
    // Without the right codecs, some Linux webviews only write a header.
    if file.metadata().map_err(readable)?.len() < SMALLEST_RECORDING {
        drop(file);
        std::fs::remove_file(&path).map_err(readable)?;
        return Err("this system's webview has no working video encoder".into());
    }
    let saved = path.display().to_string();
    last.set(path);
    Ok(saved)
}

fn body<'a>(request: &'a Request<'_>) -> Result<&'a [u8]> {
    match request.body() {
        InvokeBody::Raw(bytes) => Ok(bytes),
        InvokeBody::Json(_) => Err("Expected the contents of a file".into()),
    }
}

/// Not every Linux system says where pictures and videos belong.
fn or_in_home(app: &AppHandle, folder: tauri::Result<PathBuf>, name: &str) -> Result<PathBuf> {
    folder
        .or_else(|_| Ok(app.path().home_dir()?.join(name)))
        .map_err(|e: tauri::Error| readable(e))
}

/// Creates a file named after the current time, without replacing another.
fn create(folder: &Path, extension: &str) -> Result<(File, PathBuf)> {
    let problem = |e| format!("Cannot save in {}: {e}", folder.display());
    std::fs::create_dir_all(folder).map_err(problem)?;
    let time = chrono::Local::now().format("%Y-%m-%d %H.%M.%S");
    for copy in 1.. {
        let name = match copy {
            1 => format!("{time}.{extension}"),
            _ => format!("{time} ({copy}).{extension}"),
        };
        let path = folder.join(name);
        match File::create_new(&path) {
            Ok(file) => return Ok((file, path)),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(problem(e)),
        }
    }
    unreachable!("there is always a free name")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn files_made_at_the_same_moment_are_kept_apart() {
        let folder = std::env::temp_dir().join(format!("boxcam-test-{}", std::process::id()));
        let paths: Vec<PathBuf> = (0..3).map(|_| create(&folder, "jpg").unwrap().1).collect();
        assert!(paths.iter().all(|path| path.is_file()));
        assert!(paths[0] != paths[1] && paths[1] != paths[2] && paths[0] != paths[2]);
        std::fs::remove_dir_all(folder).unwrap();
    }
}
