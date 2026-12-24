use serde::{Deserialize, Serialize};

/// A box, in pixels of the photo it was found in.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Rect {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Detection {
    pub area: Rect,
    /// Position in [`crate::labels::COCO`].
    pub class: usize,
    pub confidence: f32,
}

impl Rect {
    fn size(&self) -> f32 {
        (self.right - self.left).max(0.0) * (self.bottom - self.top).max(0.0)
    }

    pub fn center(&self) -> (f32, f32) {
        (
            (self.left + self.right) / 2.0,
            (self.top + self.bottom) / 2.0,
        )
    }

    pub fn contains(&self, (x, y): (f32, f32)) -> bool {
        (self.left..=self.right).contains(&x) && (self.top..=self.bottom).contains(&y)
    }

    /// The same area in a picture of which left and right are swapped. Both are
    /// fractions of the picture.
    pub fn mirrored(self) -> Self {
        Self {
            left: 1.0 - self.right,
            right: 1.0 - self.left,
            ..self
        }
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

#[cfg(test)]
mod tests {
    use super::*;

    fn square(left: f32) -> Rect {
        Rect {
            left,
            top: 0.0,
            right: left + 10.0,
            bottom: 10.0,
        }
    }

    #[test]
    fn mirroring_swaps_left_and_right() {
        let area = Rect {
            left: 0.0,
            top: 0.25,
            right: 0.25,
            bottom: 1.0,
        };
        let mirrored = area.mirrored();
        assert_eq!((mirrored.left, mirrored.right), (0.75, 1.0));
        assert_eq!((mirrored.top, mirrored.bottom), (0.25, 1.0));
        assert_eq!(mirrored.mirrored(), area);
    }

    #[test]
    fn overlap_is_measured_correctly() {
        let a = square(0.0);
        assert_eq!(a.overlap(&a), 1.0);
        assert_eq!(a.overlap(&square(20.0)), 0.0);
        // Half of each box is shared: 50 / (100 + 100 - 50)
        assert!((a.overlap(&square(5.0)) - 1.0 / 3.0).abs() < 1e-6);
    }
}
