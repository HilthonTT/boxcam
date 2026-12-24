use super::{Result, readable};
use crate::model::{self, LoadedModel};
use boxcam_core::messages::{ModelStatus, Report, headers};
use boxcam_vision::Options;
use image::RgbImage;
use std::str::FromStr;
use std::time::Instant;
use tauri::ipc::{InvokeBody, Request};
use tauri::{AppHandle, State};

#[tauri::command]
pub async fn load_model(app: AppHandle) -> Result<ModelStatus> {
    tauri::async_runtime::spawn_blocking(move || model::load(&app))
        .await
        .map_err(readable)
}

/// Finds the objects in one frame. The body of the request holds its pixels, as
/// red, green, blue and alpha.
#[tauri::command]
pub async fn detect(request: Request<'_>, model: State<'_, LoadedModel>) -> Result<Report> {
    let InvokeBody::Raw(pixels) = request.body() else {
        return Err("The frame didn't arrive as pixels".into());
    };
    let width = header(&request, headers::WIDTH)?;
    let height = header(&request, headers::HEIGHT)?;
    let frame = to_photo(width, height, pixels)?;
    let options = Options {
        input_size: header::<u32>(&request, headers::INPUT_SIZE)?.clamp(64, 1280),
        min_confidence: header(&request, headers::MIN_CONFIDENCE)?,
    };
    let detector = model.get().ok_or("The model isn't loaded yet")?;

    // Detection keeps every core busy, so don't hold up the rest of the app.
    tauri::async_runtime::spawn_blocking(move || {
        let start = Instant::now();
        let detections = detector.detect(&frame, options);
        Report {
            detections,
            milliseconds: start.elapsed().as_secs_f32() * 1000.0,
        }
    })
    .await
    .map_err(readable)
}

fn header<T: FromStr>(request: &Request<'_>, name: &str) -> Result<T> {
    request
        .headers()
        .get(name)
        .and_then(|value| value.to_str().ok()?.parse().ok())
        .ok_or_else(|| format!("The header {name} is missing or wrong"))
}

/// Drops the alpha channel, which the network doesn't use.
fn to_photo(width: u32, height: u32, rgba: &[u8]) -> Result<RgbImage> {
    let expected = u128::from(width) * u128::from(height) * 4;
    if expected == 0 || rgba.len() as u128 != expected {
        return Err(format!(
            "{width} x {height} doesn't match {} bytes",
            rgba.len()
        ));
    }
    let (pixels, _) = rgba.as_chunks::<4>();
    let rgb = pixels.iter().flat_map(|&[r, g, b, _]| [r, g, b]).collect();
    RgbImage::from_raw(width, height, rgb).ok_or_else(|| "The frame has the wrong size".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frames_lose_only_their_alpha_channel() {
        let photo = to_photo(2, 1, &[1, 2, 3, 255, 4, 5, 6, 255]).unwrap();
        assert_eq!(photo.into_raw(), [1, 2, 3, 4, 5, 6]);
    }

    #[test]
    fn frames_of_the_wrong_size_are_refused() {
        assert!(to_photo(2, 1, &[0; 4]).is_err());
        assert!(to_photo(0, 0, &[]).is_err());
        assert!(to_photo(u32::MAX, u32::MAX, &[0; 4]).is_err());
    }
}
