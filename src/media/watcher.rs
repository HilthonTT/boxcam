//! Turns boxes into sightings: what came into view, and when it left again.

use boxcam_core::messages::Sighting;

use super::tracks::Group;

/// How long something must be in view to count, in milliseconds. Shorter ones
/// are usually mistakes of the network.
const STEADY: i64 = 800;
/// How long it can be away and still be the same sighting.
const AWAY: i64 = 5000;
/// How often to tell about a sighting that goes on.
const REPORT: i64 = 15_000;

#[derive(Debug, PartialEq)]
pub enum News {
    Appeared(Sighting),
    /// It is still there, or it left and this is the last of it.
    WentOn(Sighting),
}

struct Watched {
    sighting: Sighting,
    /// When it was last told about, if it was.
    told: Option<i64>,
}

#[derive(Default)]
pub struct Watcher(Vec<Watched>);

impl Watcher {
    /// Takes in what is in view at a moment, in milliseconds since 1970.
    pub fn update(&mut self, groups: &[Group], now: i64) -> Vec<News> {
        for group in groups {
            let known = self
                .0
                .iter_mut()
                .find(|watched| watched.sighting.class == group.class);
            if let Some(Watched { sighting, .. }) = known {
                sighting.until = now;
                sighting.most = sighting.most.max(group.count);
                sighting.confidence = sighting.confidence.max(group.confidence);
            } else {
                self.0.push(Watched {
                    sighting: Sighting {
                        class: group.class,
                        from: now,
                        until: now,
                        most: group.count,
                        confidence: group.confidence,
                    },
                    told: None,
                });
            }
        }
        let mut news = Vec::new();
        self.0.retain_mut(|Watched { sighting, told }| {
            let away = now - sighting.until;
            match *told {
                None if away > STEADY => return false,
                None if sighting.until - sighting.from >= STEADY => {
                    *told = Some(now);
                    news.push(News::Appeared(*sighting));
                }
                Some(_) if away > AWAY => {
                    news.push(News::WentOn(*sighting));
                    return false;
                }
                Some(last) if away == 0 && now - last >= REPORT => {
                    *told = Some(now);
                    news.push(News::WentOn(*sighting));
                }
                _ => {}
            }
            true
        });
        news
    }

    /// The last news, for when the camera closes.
    pub fn finish(&mut self) -> Vec<News> {
        std::mem::take(&mut self.0)
            .into_iter()
            .filter(|watched| watched.told.is_some())
            .map(|watched| News::WentOn(watched.sighting))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn people(count: usize) -> [Group; 1] {
        [Group {
            class: 0,
            count,
            confidence: 0.8,
        }]
    }

    #[test]
    fn a_visit_is_one_sighting() {
        let mut watcher = Watcher::default();
        assert!(watcher.update(&people(1), 0).is_empty());
        let news = watcher.update(&people(1), 1000);
        assert!(matches!(news[..], [News::Appeared(s)] if s.from == 0));
        // Away for a moment, and back with a friend.
        assert!(watcher.update(&[], 4000).is_empty());
        assert!(watcher.update(&people(2), 5000).is_empty());
        let news = watcher.update(&[], 11_000);
        assert!(matches!(news[..], [News::WentOn(s)] if (s.from, s.until, s.most) == (0, 5000, 2)));
        assert!(watcher.finish().is_empty());
    }

    #[test]
    fn glitches_dont_count() {
        let mut watcher = Watcher::default();
        watcher.update(&people(1), 0);
        assert!(watcher.update(&[], 1000).is_empty());
        assert!(watcher.update(&people(1), 1100).is_empty());
        assert!(watcher.finish().is_empty());
    }

    #[test]
    fn long_visits_are_written_down_along_the_way() {
        let mut watcher = Watcher::default();
        let news = (0..=40)
            .flat_map(|second| watcher.update(&people(1), second * 1000))
            .count();
        assert_eq!(news, 3);
        assert_eq!(watcher.finish().len(), 1);
    }
}
