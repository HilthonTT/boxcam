//! Remembers what the camera saw, in one folder per day: a log with a line for
//! every change, and a picture of every sighting.

use super::captures::body;
use super::{Result, readable};
use boxcam_core::labels::COCO;
use boxcam_core::messages::{Remembered, Sighting, headers};
use chrono::{Local, NaiveDate, TimeZone};
use std::collections::BTreeMap;
use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use tauri::ipc::Request;
use tauri::{AppHandle, Manager};

const LOG: &str = "log.jsonl";
/// How many sightings a search gives at most.
const MOST_FOUND: usize = 200;

/// Adds a sighting that just began. The body of the request is its picture.
#[tauri::command]
pub async fn add_sighting(app: AppHandle, request: Request<'_>) -> Result<()> {
    let sighting = request
        .headers()
        .get(headers::SIGHTING)
        .and_then(|value| serde_json::from_slice(value.as_bytes()).ok())
        .ok_or("The sighting is missing or wrong")?;
    let folder = write(&folder(&app)?, &sighting)?;
    std::fs::write(folder.join(picture(&sighting)), body(&request)?).map_err(readable)
}

/// Writes down how a sighting went on.
#[tauri::command]
pub async fn update_sighting(app: AppHandle, sighting: Sighting) -> Result<()> {
    write(&folder(&app)?, &sighting).map(drop)
}

/// The days with sightings, such as "2026-12-24", the newest first.
#[tauri::command]
pub async fn history_days(app: AppHandle) -> Result<Vec<String>> {
    let days = days(&folder(&app)?);
    Ok(days.iter().rev().map(ToString::to_string).collect())
}

/// Everything that was seen on a day, the newest first.
#[tauri::command]
pub async fn history_of(app: AppHandle, day: NaiveDate) -> Result<Vec<Remembered>> {
    Ok(read(&folder(&app)?.join(day.to_string())))
}

/// The newest sightings of one kind of object, on any day.
#[tauri::command]
pub async fn find_sightings(app: AppHandle, class: usize) -> Result<Vec<Remembered>> {
    let folder = folder(&app)?;
    Ok(days(&folder)
        .iter()
        .rev()
        .flat_map(|day| read(&folder.join(day.to_string())))
        .filter(|remembered| remembered.sighting.class == class)
        .take(MOST_FOUND)
        .collect())
}

/// Forgets everything but the last days, or really everything with 0 days.
#[tauri::command]
pub async fn forget_history(app: AppHandle, keep_days: u32) -> Result<()> {
    let folder = folder(&app)?;
    let today = Local::now().date_naive();
    for day in days(&folder) {
        if (today - day).num_days() >= i64::from(keep_days) {
            std::fs::remove_dir_all(folder.join(day.to_string())).map_err(readable)?;
        }
    }
    Ok(())
}

pub fn folder(app: &AppHandle) -> Result<PathBuf> {
    Ok(app.path().app_data_dir().map_err(readable)?.join("history"))
}

/// Only counts folders that are named after a day.
fn days(folder: &Path) -> Vec<NaiveDate> {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return Vec::new();
    };
    let mut days: Vec<NaiveDate> = entries
        .flatten()
        .filter_map(|entry| entry.file_name().to_str()?.parse().ok())
        .collect();
    days.sort();
    days
}

/// Adds a line to the log of the day it began, and returns the folder of it.
fn write(folder: &Path, sighting: &Sighting) -> Result<PathBuf> {
    if sighting.class >= COCO.len() {
        return Err("There is no such kind of object".into());
    }
    let began = Local
        .timestamp_millis_opt(sighting.from)
        .single()
        .ok_or("There is no such moment")?;
    let folder = folder.join(began.date_naive().to_string());
    std::fs::create_dir_all(&folder).map_err(readable)?;
    let mut log: File = OpenOptions::new()
        .create(true)
        .append(true)
        .open(folder.join(LOG))
        .map_err(readable)?;
    let line = serde_json::to_string(sighting).map_err(readable)?;
    // In one go, so that a crash can't leave half a line in the middle.
    log.write_all(format!("{line}\n").as_bytes())
        .map_err(readable)?;
    Ok(folder)
}

/// The sightings of one day, each as it was last written down.
fn read(folder: &Path) -> Vec<Remembered> {
    let log = std::fs::read_to_string(folder.join(LOG)).unwrap_or_default();
    // A line that can't be read isn't worth losing the rest for.
    let lines = log
        .lines()
        .filter_map(|line| serde_json::from_str(line).ok());
    let newest: BTreeMap<(i64, usize), Sighting> = lines
        .map(|sighting: Sighting| ((sighting.from, sighting.class), sighting))
        .collect();
    newest
        .into_values()
        .rev()
        .map(|sighting| {
            let picture = folder.join(picture(&sighting));
            Remembered {
                sighting,
                picture: picture.is_file().then(|| picture.display().to_string()),
            }
        })
        .collect()
}

fn picture(sighting: &Sighting) -> String {
    format!("{}-{}.jpg", sighting.from, sighting.class)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_last_state_of_a_sighting_counts() {
        let folder = std::env::temp_dir().join(format!("boxcam-history-{}", std::process::id()));
        let sighting = |class, from, until| Sighting {
            class,
            from,
            until,
            most: 1,
            confidence: 0.5,
        };
        let start = 1_766_577_600_000;
        write(&folder, &sighting(0, start, start)).unwrap();
        write(&folder, &sighting(5, start + 1000, start + 1000)).unwrap();
        let day = write(&folder, &sighting(0, start, start + 9000)).unwrap();
        std::fs::write(day.join(format!("{start}-0.jpg")), "picture").unwrap();
        let mut log = OpenOptions::new().append(true).open(day.join(LOG)).unwrap();
        log.write_all(b"half a li").unwrap();

        let found = read(&day);
        assert_eq!(days(&folder).len(), 1);
        assert_eq!(found.len(), 2);
        assert_eq!(found[0].sighting, sighting(5, start + 1000, start + 1000));
        assert_eq!(found[1].sighting, sighting(0, start, start + 9000));
        assert!(found[0].picture.is_none() && found[1].picture.is_some());
        assert!(write(&folder, &sighting(80, start, start)).is_err());
        std::fs::remove_dir_all(folder).unwrap();
    }
}
