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
    fn overlap_is_measured_correctly() {
        let a = square(0.0);
        assert_eq!(a.overlap(&a), 1.0);
        assert_eq!(a.overlap(&square(20.0)), 0.0);
        // Half of each box is shared: 50 / (100 + 100 - 50)
        assert!((a.overlap(&square(5.0)) - 1.0 / 3.0).abs() < 1e-6);
    }
}
