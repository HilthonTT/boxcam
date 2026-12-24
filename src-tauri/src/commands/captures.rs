//! Saves photos and recordings in the user's own folders.

use super::{Result, readable};
use boxcam_core::messages::Capture;
use std::fs::{DirEntry, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};
use std::time::UNIX_EPOCH;
use tauri::ipc::{InvokeBody, Request};
use tauri::{AppHandle, Manager, State};
use tauri_plugin_opener::OpenerExt;

/// In bytes. Even a single frame takes more than this.
const SMALLEST_RECORDING: u64 = 2048;
const VIDEOS: [&str; 2] = ["webm", "mp4"];

/// The recording that is being made. It arrives in pieces, so a long one never
/// has to fit in memory and a crash loses only the last second.
#[derive(Default)]
pub struct Recording(Mutex<Option<(File, PathBuf)>>);

#[tauri::command]
pub async fn save_photo(app: AppHandle, request: Request<'_>) -> Result<()> {
    let bytes = body(&request)?;
    let (mut file, _) = create(&photos(&app)?, "jpg")?;
    file.write_all(bytes).map_err(readable)?;
    Ok(())
}

#[tauri::command]
pub async fn start_recording(
    app: AppHandle,
    recording: State<'_, Recording>,
    extension: String,
) -> Result<()> {
    if !VIDEOS.contains(&extension.as_str()) {
        return Err(format!("Cannot record .{extension} files"));
    }
    let new = create(&recordings(&app)?, &extension)?;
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

#[tauri::command]
pub async fn finish_recording(recording: State<'_, Recording>) -> Result<()> {
    let mut recording = recording.0.lock().unwrap_or_else(PoisonError::into_inner);
    let (file, path) = recording.take().ok_or("No recording was started")?;
    // Without the right codecs, some Linux webviews only write a header.
    if file.metadata().map_err(readable)?.len() < SMALLEST_RECORDING {
        drop(file);
        std::fs::remove_file(&path).map_err(readable)?;
        return Err("this system's webview has no working video encoder".into());
    }
    Ok(())
}

/// All photos and recordings, the newest first.
#[tauri::command]
pub async fn list_captures(app: AppHandle) -> Result<Vec<Capture>> {
    let mut captures = Vec::new();
    for (folder, is_video) in [(photos(&app)?, false), (recordings(&app)?, true)] {
        // Without the folder, nothing was saved yet.
        let Ok(files) = std::fs::read_dir(folder) else {
            continue;
        };
        captures.extend(files.flatten().filter_map(|file| describe(&file, is_video)));
    }
    captures.sort_by_key(|capture| std::cmp::Reverse(capture.made));
    Ok(captures)
}

fn describe(file: &DirEntry, is_video: bool) -> Option<Capture> {
    let path = file.path();
    let kinds: &[&str] = if is_video { &VIDEOS } else { &["jpg"] };
    let extension = path.extension()?.to_str()?;
    let about = file.metadata().ok()?;
    if !about.is_file() || !kinds.contains(&extension) {
        return None;
    }
    let made = about.modified().ok()?.duration_since(UNIX_EPOCH).ok()?;
    Some(Capture {
        name: path.file_stem()?.to_str()?.into(),
        path: path.to_str()?.into(),
        is_video,
        made: made.as_millis() as i64,
        bytes: about.len(),
    })
}

#[tauri::command]
pub async fn delete_capture(app: AppHandle, path: PathBuf) -> Result<()> {
    std::fs::remove_file(ours(&app, &path)?).map_err(readable)
}

/// Opens it in the app that the system uses for such files.
#[tauri::command]
pub async fn open_capture(app: AppHandle, path: PathBuf) -> Result<()> {
    let path = ours(&app, &path)?;
    app.opener()
        .open_path(path.display().to_string(), None::<&str>)
        .map_err(|_| format!("No app opened it. The file is {}", path.display()))
}

/// Shows it in the file manager.
#[tauri::command]
pub async fn reveal_capture(app: AppHandle, path: PathBuf) -> Result<()> {
    let path = ours(&app, &path)?;
    app.opener()
        .reveal_item_in_dir(&path)
        .map_err(|_| format!("The folder didn't open. The file is {}", path.display()))
}

/// The interface may only touch files that boxcam saved.
fn ours(app: &AppHandle, path: &Path) -> Result<PathBuf> {
    let path = path.canonicalize().map_err(readable)?;
    let is_ours = [photos(app)?, recordings(app)?]
        .iter()
        .filter_map(|folder| folder.canonicalize().ok())
        .any(|folder| path.parent() == Some(&folder));
    if is_ours && path.is_file() {
        Ok(path)
    } else {
        Err("This file isn't from boxcam".into())
    }
}

pub fn photos(app: &AppHandle) -> Result<PathBuf> {
    Ok(or_in_home(app, app.path().picture_dir(), "Pictures")?.join("boxcam"))
}

pub fn recordings(app: &AppHandle) -> Result<PathBuf> {
    Ok(or_in_home(app, app.path().video_dir(), "Videos")?.join("boxcam"))
}

pub fn body<'a>(request: &'a Request<'_>) -> Result<&'a [u8]> {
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
