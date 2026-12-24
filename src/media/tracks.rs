//! Follows objects from one detection to the next, so that boxes glide along
//! instead of jumping, and don't blink when the network misses one.

use boxcam_core::{Detection, Rect};

/// Boxes of the same kind that overlap at least this much are the same object.
const SAME_OBJECT: f32 = 0.2;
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
}

#[derive(Default)]
pub struct Tracks(Vec<Track>);

/// All objects of the same kind.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Group {
    pub class: usize,
    pub count: usize,
}

impl Tracks {
    pub fn all(&self) -> &[Track] {
        &self.0
    }

    /// Takes in what was found in a frame of this size.
    pub fn update(&mut self, detections: &[Detection], width: f32, height: f32) {
        let mut waiting: Vec<usize> = (0..self.0.len()).collect();
        for detection in detections {
            let area = Rect {
                left: detection.area.left / width,
                top: detection.area.top / height,
                right: detection.area.right / width,
                bottom: detection.area.bottom / height,
            };
            let best = waiting
                .iter()
                .enumerate()
                .filter(|(_, track)| self.0[**track].class == detection.class)
                .map(|(i, track)| (i, self.0[*track].target.overlap(&area)))
                .max_by(|a, b| a.1.total_cmp(&b.1))
                .filter(|(_, overlap)| *overlap >= SAME_OBJECT);
            if let Some((i, _)) = best {
                let track = &mut self.0[waiting.swap_remove(i)];
                track.target = area;
                track.confidence = detection.confidence;
                track.missed = 0;
            } else {
                self.0.push(Track {
                    class: detection.class,
                    confidence: detection.confidence,
                    area,
                    strength: 0.0,
                    target: area,
                    missed: 0,
                });
            }
        }
        for track in waiting {
            self.0[track].missed += 1;
        }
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
        let mut groups: Vec<Group> = Vec::new();
        for track in self.0.iter().filter(|track| track.missed < PATIENCE) {
            match groups.iter_mut().find(|group| group.class == track.class) {
                Some(group) => group.count += 1,
                None => groups.push(Group {
                    class: track.class,
                    count: 1,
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
        tracks.update(&[detection(0, 0.0)], 100.0, 100.0);
        tracks.settle();
        tracks.update(&[detection(0, 10.0)], 100.0, 100.0);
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
        tracks.update(&[detection(0, 0.0)], 100.0, 100.0);
        tracks.settle();
        tracks.update(&[], 100.0, 100.0);
        tracks.settle();
        assert_eq!(tracks.groups().len(), 1);
        tracks.update(&[], 100.0, 100.0);
        assert!(tracks.groups().is_empty());
        tracks.settle();
        assert!(tracks.all().is_empty());
    }

    #[test]
    fn different_kinds_are_different_objects() {
        let mut tracks = Tracks::default();
        tracks.update(&[detection(5, 0.0), detection(0, 0.0)], 100.0, 100.0);
        tracks.update(&[detection(0, 0.0), detection(0, 50.0)], 100.0, 100.0);
        let group = |class, count| Group { class, count };
        assert_eq!(tracks.groups(), [group(0, 2), group(5, 1)]);
    }
}
