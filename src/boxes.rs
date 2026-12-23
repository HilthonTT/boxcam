#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

#[derive(Clone, Debug)]
pub struct Detection {
    pub area: Rect,
    pub class: usize,
    pub confidence: f32,
}

impl Rect {
    fn size(&self) -> f32 {
        (self.right - self.left).max(0.0) * (self.bottom - self.top).max(0.0)
    }

    /// Intersection over union: 0 = no overlap, 1 = identical boxes.
    pub fn overlap(&self, other: &Rect) -> f32 {
        let shared = Rect {
            left: self.left.max(other.left),
            top: self.top.max(other.top),
            right: self.right.min(other.right),
            bottom: self.bottom.min(other.bottom),
        }
        .size();

        let total = self.size() + other.size() - shared;
        if total > 0.0 { shared / total } else { 0.0 }
    }
}

pub fn remove_duplicates(mut found: Vec<Detection>, max_overlap: f32) -> Vec<Detection> {
    found.sort_by(|a, b| b.confidence.total_cmp(&a.confidence));

    let mut kept: Vec<Detection> = Vec::new();

    for candidate in found {
        let duplicate = kept
            .iter()
            .any(|k| k.class == candidate.class && k.area.overlap(&candidate.area) > max_overlap);
        if !duplicate {
            kept.push(candidate);
        }
    }

    kept
}

#[cfg(test)]
mod tests {
    use super::*;

    fn detection(left: f32, class: usize, confidence: f32) -> Detection {
        let area = Rect {
            left,
            top: 0.0,
            right: left + 10.0,
            bottom: 10.0,
        };
        Detection {
            area,
            class,
            confidence,
        }
    }

    #[test]
    fn overlap_is_measured_correctly() {
        let a = detection(0.0, 0, 1.0).area;
        assert_eq!(a.overlap(&a), 1.0);
        assert_eq!(a.overlap(&detection(20.0, 0, 1.0).area), 0.0);
        // Half of each box is shared: 50 / (100 + 100 - 50)
        assert!((a.overlap(&detection(5.0, 0, 1.0).area) - 1.0 / 3.0).abs() < 1e-6);
    }

    #[test]
    fn keeps_the_most_certain_box_of_each_object() {
        let kept = remove_duplicates(
            vec![
                detection(1.0, 0, 0.6), // duplicate of the next one
                detection(0.0, 0, 0.9),
                detection(0.0, 1, 0.5),  // same place, other class
                detection(50.0, 0, 0.4), // same class, other place
            ],
            0.45,
        );
        let confidences: Vec<f32> = kept.iter().map(|d| d.confidence).collect();
        assert_eq!(confidences, vec![0.9, 0.5, 0.4]);
    }
}
