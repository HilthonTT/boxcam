//! Follows objects from one detection to the next, so that boxes glide along
//! instead of jumping, and don't blink when the network misses one.

use boxcam_core::{Detection, Rect};

/// Boxes of the same kind that overlap at least this much are the same object.
const SAME_OBJECT: f32 = 0.2;
/// Two boxes that overlap this much are the same object, whatever the network
/// calls it.
const SURELY_SAME: f32 = 0.75;
/// How often in a row an object must look like another kind before it is one.
const CONVINCED: u32 = 3;
/// An object that is already there may be this much less certain than a new one.
pub const BENEFIT_OF_DOUBT: f32 = 0.55;
/// How often in a row an object can be missed before its box goes away.
const PATIENCE: u32 = 2;
/// Roughly how long a box takes to reach its place, in milliseconds.
const GLIDE: f32 = 70.0;

/// One object, with its area as fractions of the picture, from 0 to 1.
#[derive(Clone, Debug, PartialEq)]
pub struct Track {
    pub class: usize,
    pub confidence: f32,
    /// Where the box is drawn now.
    pub area: Rect,
    /// How visible the box is, from 0 to 1.
    pub strength: f32,
    /// Where the object was last seen.
    target: Rect,
    missed: u32,
    /// Another kind that it looked like lately, and how often in a row.
    doubt: Option<(usize, u32)>,
}

impl Track {
    fn seen(&mut self, area: Rect) {
        self.target = area;
        self.missed = 0;
    }

    /// Only believes that it is another kind after a few times in a row.
    fn looks_like(&mut self, detection: &Detection) {
        let times = match self.doubt {
            Some((class, times)) if class == detection.class => times + 1,
            _ => 1,
        };
        self.doubt = Some((detection.class, times));
        if times >= CONVINCED {
            self.class = detection.class;
            self.confidence = detection.confidence;
            self.doubt = None;
        }
    }
}

#[derive(Default)]
pub struct Tracks(Vec<Track>);

/// All objects of the same kind.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Group {
    pub class: usize,
    pub count: usize,
    /// Of the most certain one.
    pub confidence: f32,
}

impl Tracks {
    pub fn all(&self) -> &[Track] {
        &self.0
    }

    /// Takes in what was found in a frame of this size. New objects have to be
    /// at least `min_confidence` certain; the ones that are already there may be
    /// less, which keeps them from coming and going.
    pub fn update(
        &mut self,
        detections: &[Detection],
        width: f32,
        height: f32,
        min_confidence: f32,
    ) {
        let mut waiting: Vec<usize> = (0..self.0.len()).collect();
        let mut unknown = Vec::new();
        for detection in detections {
            let area = Rect {
                left: detection.area.left / width,
                top: detection.area.top / height,
                right: detection.area.right / width,
                bottom: detection.area.bottom / height,
            };
            let same = self.closest(&waiting, area, SAME_OBJECT, Some(detection.class));
            let Some(i) = same else {
                unknown.push((detection, area));
                continue;
            };
            let track = &mut self.0[waiting.swap_remove(i)];
            track.seen(area);
            track.confidence = detection.confidence;
            track.doubt = None;
        }
        for (detection, area) in unknown {
            // The same object, but it looks like something else now.
            if let Some(i) = self.closest(&waiting, area, SURELY_SAME, None) {
                let track = &mut self.0[waiting.swap_remove(i)];
                track.seen(area);
                track.looks_like(detection);
                continue;
            }
            let everything: Vec<usize> = (0..self.0.len()).collect();
            let is_double = self
                .closest(&everything, area, SURELY_SAME, None)
                .is_some_and(|i| self.0[i].missed == 0);
            if !is_double && detection.confidence >= min_confidence {
                self.0.push(Track {
                    class: detection.class,
                    confidence: detection.confidence,
                    area,
                    strength: 0.0,
                    target: area,
                    missed: 0,
                    doubt: None,
                });
            }
        }
        for track in waiting {
            self.0[track].missed += 1;
        }
    }

    /// Which of these tracks overlaps the area the most, and at least this much.
    fn closest(
        &self,
        tracks: &[usize],
        area: Rect,
        least: f32,
        class: Option<usize>,
    ) -> Option<usize> {
        tracks
            .iter()
            .enumerate()
            .filter(|(_, track)| class.is_none_or(|class| self.0[**track].class == class))
            .map(|(i, track)| (i, self.0[*track].target.overlap(&area)))
            .filter(|(_, overlap)| *overlap >= least)
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(i, _)| i)
    }

    /// Moves the boxes along. Returns whether anything looks different.
    pub fn step(&mut self, milliseconds: f32) -> bool {
        let part = 1.0 - (-milliseconds / GLIDE).exp();
        let mut moved = false;
        for track in &mut self.0 {
            let strength = if track.missed < PATIENCE { 1.0 } else { 0.0 };
            for (value, target) in [
                (&mut track.area.left, track.target.left),
                (&mut track.area.top, track.target.top),
                (&mut track.area.right, track.target.right),
                (&mut track.area.bottom, track.target.bottom),
                (&mut track.strength, strength),
            ] {
                if *value == target {
                    continue;
                }
                moved = true;
                *value += (target - *value) * part;
                // Too small to see, so stop here.
                if (target - *value).abs() < 0.0005 {
                    *value = target;
                }
            }
        }
        self.0
            .retain(|track| track.missed < PATIENCE || track.strength > 0.0);
        moved
    }

    /// Skips the movement, for pictures that stand still.
    pub fn settle(&mut self) {
        self.step(f32::INFINITY);
    }

    /// Always in the same order, so the text doesn't jump around.
    pub fn groups(&self) -> Vec<Group> {
        self.groups_in(None)
    }

    /// Only the objects with their middle in this zone, if there is one.
    pub fn groups_in(&self, zone: Option<Rect>) -> Vec<Group> {
        let mut groups: Vec<Group> = Vec::new();
        let inside = |track: &&Track| zone.is_none_or(|zone| zone.contains(track.target.center()));
        let there = self.0.iter().filter(|track| track.missed < PATIENCE);
        for track in there.filter(inside) {
            match groups.iter_mut().find(|group| group.class == track.class) {
                Some(group) => {
                    group.count += 1;
                    group.confidence = group.confidence.max(track.confidence);
                }
                None => groups.push(Group {
                    class: track.class,
                    count: 1,
                    confidence: track.confidence,
                }),
            }
        }
        groups.sort_by_key(|group| group.class);
        groups
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn detection(class: usize, left: f32) -> Detection {
        Detection {
            area: Rect {
                left,
                top: 0.0,
                right: left + 50.0,
                bottom: 100.0,
            },
            class,
            confidence: 0.9,
        }
    }

    #[test]
    fn boxes_glide_to_where_the_object_went() {
        let mut tracks = Tracks::default();
        tracks.update(&[detection(0, 0.0)], 100.0, 100.0, 0.4);
        tracks.settle();
        tracks.update(&[detection(0, 10.0)], 100.0, 100.0, 0.4);
        assert_eq!(tracks.all().len(), 1);
        assert!(tracks.step(16.0));
        let left = tracks.all()[0].area.left;
        assert!(left > 0.0 && left < 0.1, "{left}");
        tracks.settle();
        assert_eq!(tracks.all()[0].area.left, 0.1);
        assert!(!tracks.step(16.0));
    }

    #[test]
    fn one_miss_doesnt_hide_a_box() {
        let mut tracks = Tracks::default();
        tracks.update(&[detection(0, 0.0)], 100.0, 100.0, 0.4);
        tracks.settle();
        tracks.update(&[], 100.0, 100.0, 0.4);
        tracks.settle();
        assert_eq!(tracks.groups().len(), 1);
        tracks.update(&[], 100.0, 100.0, 0.4);
        assert!(tracks.groups().is_empty());
        tracks.settle();
        assert!(tracks.all().is_empty());
    }

    #[test]
    fn different_kinds_are_different_objects() {
        let mut tracks = Tracks::default();
        tracks.update(&[detection(5, 0.0), detection(0, 50.0)], 100.0, 100.0, 0.4);
        tracks.update(&[detection(0, 20.0), detection(0, 50.0)], 100.0, 100.0, 0.4);
        let group = |class, count| Group {
            class,
            count,
            confidence: 0.9,
        };
        assert_eq!(tracks.groups(), [group(0, 2), group(5, 1)]);
    }

    #[test]
    fn only_objects_in_the_zone_count() {
        let mut tracks = Tracks::default();
        tracks.update(&[detection(0, 0.0), detection(0, 50.0)], 100.0, 100.0, 0.4);
        let zone = Rect {
            left: 0.6,
            top: 0.0,
            right: 1.0,
            bottom: 1.0,
        };
        assert_eq!(tracks.groups()[0].count, 2);
        assert_eq!(tracks.groups_in(Some(zone))[0].count, 1);
        let corner = Rect { left: 0.9, ..zone };
        assert!(tracks.groups_in(Some(corner)).is_empty());
    }

    #[test]
    fn less_certain_objects_stay_but_dont_appear() {
        let unsure = Detection {
            confidence: 0.3,
            ..detection(0, 0.0)
        };
        let mut tracks = Tracks::default();
        tracks.update(std::slice::from_ref(&unsure), 100.0, 100.0, 0.4);
        assert!(tracks.groups().is_empty());
        tracks.update(&[detection(0, 0.0)], 100.0, 100.0, 0.4);
        for _ in 0..5 {
            tracks.update(std::slice::from_ref(&unsure), 100.0, 100.0, 0.4);
        }
        assert_eq!(tracks.groups().len(), 1);
    }

    #[test]
    fn a_moment_of_doubt_doesnt_change_what_it_is() {
        let (cat, dog) = (detection(15, 0.0), detection(16, 0.0));
        let mut tracks = Tracks::default();
        // Both at once are one object, named after the most certain kind.
        tracks.update(&[cat.clone(), dog.clone()], 100.0, 100.0, 0.4);
        assert_eq!(tracks.all().len(), 1);
        for frame in [&dog, &dog, &cat, &dog, &dog] {
            tracks.update(std::slice::from_ref(frame), 100.0, 100.0, 0.4);
            assert_eq!(tracks.all()[0].class, 15);
        }
        tracks.update(std::slice::from_ref(&dog), 100.0, 100.0, 0.4);
        assert_eq!((tracks.all().len(), tracks.all()[0].class), (1, 16));
    }
}
