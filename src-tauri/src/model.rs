//! Finds the trained model and keeps it in memory.

use boxcam_core::messages::ModelStatus;
use boxcam_vision::Detector;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use tauri::{AppHandle, Manager};

const FILE: &str = "yolov8n.onnx";

#[derive(Default)]
pub struct LoadedModel(Mutex<Option<Arc<Detector>>>);

impl LoadedModel {
    pub fn get(&self) -> Option<Arc<Detector>> {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    fn set(&self, detector: Detector) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = Some(Arc::new(detector));
    }
}

/// Loads the model, unless that has already happened.
pub fn load(app: &AppHandle) -> ModelStatus {
    let loaded = app.state::<LoadedModel>();
    if loaded.get().is_some() {
        return ModelStatus::Ready;
    }
    let places = places(app);
    let Some(path) = places.iter().find(|path| path.is_file()) else {
        let expected = places.first().map(|path| path.display().to_string());
        return ModelStatus::Missing {
            expected: expected.unwrap_or_else(|| FILE.into()),
        };
    };
    match Detector::load(path) {
        Ok(detector) => {
            loaded.set(detector);
            ModelStatus::Ready
        }
        Err(error) => ModelStatus::Broken {
            path: path.display().to_string(),
            reason: error.to_string(),
        },
    }
}

/// Everywhere the model may be, the most important place first.
fn places(app: &AppHandle) -> Vec<PathBuf> {
    let in_models = |folder: &Path| folder.join("models").join(FILE);
    let mut places = Vec::new();
    // The user's own model wins from the one that came with the app.
    places.extend(app.path().app_data_dir().map(|folder| in_models(&folder)));
    places.extend(app.path().resource_dir().map(|folder| in_models(&folder)));
    if cfg!(debug_assertions) {
        // While developing: the models folder of the repository.
        places.extend(
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .parent()
                .map(in_models),
        );
    }
    places
}
