//! Does something when a certain kind of object comes into view.

use boxcam_core::labels::{COCO, count};
use boxcam_core::messages::Sighting;
use leptos::prelude::*;
use leptos::task::spawn_local;
use serde::{Deserialize, Serialize};

use crate::components::toasts::Toasts;
use crate::settings::remembered;
use crate::{ipc, time};

/// How long an alert stays quiet after it went off, in milliseconds.
const QUIET: i64 = 30_000;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Alert {
    /// Position in [`COCO`]. There is at most one alert for each.
    pub class: usize,
    pub notify: bool,
    pub photo: bool,
    /// When it last went off.
    pub last: Option<i64>,
}

impl Alert {
    fn is_due(&self, class: usize, now: i64) -> bool {
        let quiet = self.last.is_some_and(|last| now - last < QUIET);
        self.class == class && (self.notify || self.photo) && !quiet
    }
}

#[derive(Clone, Copy)]
pub struct Alerts(pub RwSignal<Vec<Alert>>);

impl Alerts {
    pub fn provide() {
        let alerts: RwSignal<Vec<Alert>> = remembered("boxcam.alerts");
        // Kinds that don't exist can only come from a damaged file.
        alerts.update_untracked(|alerts| alerts.retain(|alert| alert.class < COCO.len()));
        provide_context(Self(alerts));
    }

    pub fn get() -> Self {
        expect_context()
    }

    pub fn add(self, class: usize) {
        self.0.update(|alerts| {
            if alerts.iter().all(|alert| alert.class != class) {
                alerts.push(Alert {
                    class,
                    notify: true,
                    photo: false,
                    last: None,
                });
            }
        });
    }

    pub fn remove(self, class: usize) {
        self.0
            .update(|alerts| alerts.retain(|alert| alert.class != class));
    }

    pub fn change(self, class: usize, change: impl FnOnce(&mut Alert)) {
        self.0.update(|alerts| {
            if let Some(alert) = alerts.iter_mut().find(|alert| alert.class == class) {
                change(alert);
            }
        });
    }

    /// Something came into view. Returns whether to take a photo.
    pub fn appeared(self, sighting: &Sighting, toasts: Toasts) -> bool {
        let now = time::now();
        let due = self.0.with_untracked(|alerts| {
            alerts
                .iter()
                .find(|alert| alert.is_due(sighting.class, now))
                .cloned()
        });
        let Some(alert) = due else { return false };
        self.change(alert.class, |alert| alert.last = Some(now));
        if alert.notify {
            let title = format!("{} in view", count(sighting.class, sighting.most));
            let text = format!("Seen at {}", time::clock(sighting.from));
            spawn_local(async move {
                if let Err(error) = ipc::notify(&title, &text).await {
                    toasts.error(format!("The notification didn't show: {error}"));
                }
            });
        }
        alert.photo
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn alerts_dont_repeat_themselves() {
        let mut alert = Alert {
            class: 16,
            notify: true,
            photo: false,
            last: None,
        };
        assert!(alert.is_due(16, 1000));
        assert!(!alert.is_due(0, 1000));
        alert.last = Some(1000);
        assert!(!alert.is_due(16, 1000 + QUIET - 1));
        assert!(alert.is_due(16, 1000 + QUIET));
        alert.notify = false;
        assert!(!alert.is_due(16, 1000 + QUIET));
    }
}
