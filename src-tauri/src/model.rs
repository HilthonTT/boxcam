//! Finds the trained networks and keeps the ones in use in memory.

use boxcam_core::messages::{ModelStatus, Network};
use boxcam_vision::Detector;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use tauri::{AppHandle, Manager};

#[derive(Default)]
pub struct LoadedModels(Mutex<HashMap<char, Arc<Detector>>>);

/// Looks for networks, and loads the fastest one to see if it works.
pub fn status(app: &AppHandle) -> ModelStatus {
    let networks: Vec<Network> = Network::ALL
        .into_iter()
        .filter(|network| find(app, *network).is_some())
        .collect();
    let Some(first) = networks.first() else {
        let file = Network::Nano.file();
        let expected = places(app).first().map(|folder| folder.join(&file));
        return ModelStatus::Missing {
            expected: expected.map_or(file, |path| path.display().to_string()),
        };
    };
    match get(app, *first) {
        Ok(_) => ModelStatus::Ready { networks },
        Err((path, reason)) => ModelStatus::Broken { path, reason },
    }
}

/// The network, which is loaded the first time. An error says which file is
/// wrong, and why.
pub fn get(app: &AppHandle, network: Network) -> Result<Arc<Detector>, (String, String)> {
    let loaded = app.state::<LoadedModels>();
    // Also held while loading, so that nothing is loaded twice.
    let mut loaded = loaded.0.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(detector) = loaded.get(&network.letter()) {
        return Ok(detector.clone());
    }
    let path = find(app, network).ok_or_else(|| (network.file(), "The file is gone".into()))?;
    let detector =
        Detector::load(&path).map_err(|e| (path.display().to_string(), e.to_string()))?;
    let detector = Arc::new(detector);
    loaded.insert(network.letter(), detector.clone());
    Ok(detector)
}

fn find(app: &AppHandle, network: Network) -> Option<PathBuf> {
    places(app)
        .into_iter()
        .map(|folder| folder.join(network.file()))
        .find(|path| path.is_file())
}

/// Every folder where networks may be, the most important one first.
fn places(app: &AppHandle) -> Vec<PathBuf> {
    let models = |folder: PathBuf| folder.join("models");
    let mut places = Vec::new();
    // The user's own networks win from the ones that came with the app.
    places.extend(app.path().app_data_dir().map(models));
    places.extend(app.path().resource_dir().map(models));
    if cfg!(debug_assertions) {
        // While developing: the models folder of the repository.
        let app = Path::new(env!("CARGO_MANIFEST_DIR"));
        places.extend(app.parent().map(|folder| models(folder.into())));
    }
    places
}
