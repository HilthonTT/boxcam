//! Does something when a certain kind of object comes into view, or into a part
//! of it.

use std::collections::HashMap;

use boxcam_core::Rect;
use boxcam_core::labels::{COCO, count};
use boxcam_core::messages::Sighting;
use leptos::prelude::*;
use leptos::task::spawn_local;
use serde::{Deserialize, Serialize};

use crate::components::toasts::Toasts;
use crate::media::tracks::Tracks;
use crate::media::watcher::{News, Watcher};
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
    /// Where to look, as fractions of the picture that isn't mirrored, or else
    /// everywhere.
    #[serde(default)]
    pub zone: Option<Rect>,
    /// When it last went off.
    pub last: Option<i64>,
}

impl Alert {
    fn is_due(&self, now: i64) -> bool {
        let quiet = self.last.is_some_and(|last| now - last < QUIET);
        (self.notify || self.photo) && !quiet
    }
}

/// Notices what comes into the zone of an alert, also if it was in view before.
struct Lookout {
    zone: Option<Rect>,
    watcher: Watcher,
}

#[derive(Default)]
struct Lookouts(HashMap<usize, Lookout>);

impl Lookouts {
    /// What just came into the zone of this alert.
    fn arrived(&mut self, alert: &Alert, tracks: &Tracks, now: i64) -> Option<Sighting> {
        let new = || Lookout {
            zone: alert.zone,
            watcher: Watcher::default(),
        };
        let lookout = self.0.entry(alert.class).or_insert_with(new);
        if lookout.zone != alert.zone {
            *lookout = new();
        }
        let mut groups = tracks.groups_in(alert.zone);
        groups.retain(|group| group.class == alert.class);
        let news = lookout.watcher.update(&groups, now);
        news.into_iter().find_map(|news| match news {
            News::Appeared(sighting) => Some(sighting),
            News::WentOn(_) => None,
        })
    }
}

#[derive(Clone, Copy)]
pub struct Alerts {
    pub all: RwSignal<Vec<Alert>>,
    lookouts: StoredValue<Lookouts>,
}

impl Alerts {
    pub fn provide() {
        let all: RwSignal<Vec<Alert>> = remembered("boxcam.alerts");
        // Kinds that don't exist can only come from a damaged file.
        all.update_untracked(|alerts| alerts.retain(|alert| alert.class < COCO.len()));
        provide_context(Self {
            all,
            lookouts: StoredValue::default(),
        });
    }

    pub fn get() -> Self {
        expect_context()
    }

    pub fn add(self, class: usize) {
        self.all.update(|alerts| {
            if alerts.iter().all(|alert| alert.class != class) {
                alerts.push(Alert {
                    class,
                    notify: true,
                    photo: false,
                    zone: None,
                    last: None,
                });
            }
        });
    }

    pub fn remove(self, class: usize) {
        self.all
            .update(|alerts| alerts.retain(|alert| alert.class != class));
        self.lookouts.update_value(|lookouts| {
            lookouts.0.remove(&class);
        });
    }

    pub fn change(self, class: usize, change: impl FnOnce(&mut Alert)) {
        self.all.update(|alerts| {
            if let Some(alert) = alerts.iter_mut().find(|alert| alert.class == class) {
                change(alert);
            }
        });
    }

    /// For when the camera closes: what it sees next is new again.
    pub fn reset(self) {
        self.lookouts.set_value(Lookouts::default());
    }

    /// Lets every alert look at what is in view. Returns whether to take a photo.
    pub fn look(self, tracks: &Tracks, toasts: Toasts) -> bool {
        let now = time::now();
        let mut photo = false;
        for alert in self.all.get_untracked() {
            let arrived = self
                .lookouts
                .try_update_value(|lookouts| lookouts.arrived(&alert, tracks, now))
                .flatten();
            let Some(sighting) = arrived.filter(|_| alert.is_due(now)) else {
                continue;
            };
            self.change(alert.class, |alert| alert.last = Some(now));
            photo |= alert.photo;
            if alert.notify {
                show(&sighting, alert.zone.is_some(), toasts);
            }
        }
        photo
    }
}

fn show(sighting: &Sighting, in_zone: bool, toasts: Toasts) {
    let place = if in_zone { "in your zone" } else { "in view" };
    let title = format!("{} {place}", count(sighting.class, sighting.most));
    let text = format!("Seen at {}", time::clock(sighting.from));
    spawn_local(async move {
        if let Err(error) = ipc::notify(&title, &text).await {
            toasts.error(format!("The notification didn't show: {error}"));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use boxcam_core::Detection;

    fn alert(zone: Option<Rect>) -> Alert {
        Alert {
            class: 16,
            notify: true,
            photo: false,
            zone,
            last: None,
        }
    }

    #[test]
    fn alerts_dont_repeat_themselves() {
        let mut alert = alert(None);
        assert!(alert.is_due(1000));
        alert.last = Some(1000);
        assert!(!alert.is_due(1000 + QUIET - 1));
        assert!(alert.is_due(1000 + QUIET));
        alert.notify = false;
        assert!(!alert.is_due(1000 + QUIET));
    }

    #[test]
    fn walking_into_the_zone_counts() {
        let zone = Rect {
            left: 0.5,
            top: 0.0,
            right: 1.0,
            bottom: 1.0,
        };
        let (everywhere, door) = (alert(None), alert(Some(zone)));
        let (mut one, mut other) = (Lookouts::default(), Lookouts::default());
        let mut tracks = Tracks::default();
        let mut arrivals = Vec::new();
        // A dog walks from left to right in 4 seconds.
        for step in 0..=40u8 {
            let left = f32::from(step) * 2.0;
            let dog = Detection {
                area: Rect {
                    left,
                    top: 0.0,
                    right: left + 20.0,
                    bottom: 50.0,
                },
                class: 16,
                confidence: 0.9,
            };
            tracks.update(&[dog], 100.0, 100.0, 0.4);
            let now = i64::from(step) * 100;
            for (name, alert, lookouts) in
                [("view", &everywhere, &mut one), ("zone", &door, &mut other)]
            {
                if lookouts.arrived(alert, &tracks, now).is_some() {
                    arrivals.push((name, now));
                }
            }
        }
        // Both after being there for 0.8 seconds.
        assert_eq!(arrivals, [("view", 800), ("zone", 2800)]);
    }

    #[test]
    fn alerts_from_before_there_were_zones_still_work() {
        let old = r#"{"class":16,"notify":true,"photo":false,"last":null}"#;
        assert_eq!(serde_json::from_str::<Alert>(old).unwrap(), alert(None));
    }
}
