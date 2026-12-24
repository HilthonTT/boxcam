use crate::Result;
use crate::nn::{Conv, Tensor, sigmoid, silu};
use crate::onnx::Weights;
use boxcam_core::labels::COCO;
use boxcam_core::{Detection, Rect};

use super::INPUT_SIZE;

/// Each side of a box is predicted as a distribution over 16 distances.
const DISTANCES: usize = 16;

/// Predicts, for every grid cell, where a box is and what is in it.
pub struct Head {
    position: [Conv; 3],
    class: [Conv; 3],
}

impl Head {
    pub fn load(w: &Weights, size: usize) -> Result<Self> {
        let branch = |name: &str| -> Result<[Conv; 3]> {
            let layer = format!("model.22.{name}.{size}");
            Ok([
                w.conv(&format!("{layer}.0.conv"))?,
                w.conv(&format!("{layer}.1.conv"))?,
                w.conv(&format!("{layer}.2"))?,
            ])
        };
        let head = Self {
            position: branch("cv2")?,
            class: branch("cv3")?,
        };
        if head.class[2].outputs != COCO.len() {
            return Err(format!(
                "The model knows {} classes, but labels.rs lists {}",
                head.class[2].outputs,
                COCO.len()
            )
            .into());
        }
        Ok(head)
    }

    pub fn detect(&self, features: &Tensor, min_confidence: f32, found: &mut Vec<Detection>) {
        let run = |[a, b, c]: &[Conv; 3]| c.run(&silu(b.run(&silu(a.run(features, 1)), 1)), 1);
        let position = run(&self.position);
        let class = run(&self.class);

        // Size of one grid cell in pixels: 8, 16 or 32
        let cell = INPUT_SIZE as f32 / features.width as f32;

        for y in 0..features.height {
            for x in 0..features.width {
                let (best, score) = (0..class.channels)
                    .map(|c| (c, class.at(c, y, x)))
                    .max_by(|a, b| a.1.total_cmp(&b.1))
                    .expect("there is at least one class");
                let confidence = sigmoid(score);
                if confidence < min_confidence {
                    continue;
                }
                // Distances from the cell's centre to the four sides of the box.
                let side = |s: usize| {
                    distance((0..DISTANCES).map(|d| position.at(s * DISTANCES + d, y, x)))
                };
                let (cx, cy) = (x as f32 + 0.5, y as f32 + 0.5);
                let area = Rect {
                    left: (cx - side(0)) * cell,
                    top: (cy - side(1)) * cell,
                    right: (cx + side(2)) * cell,
                    bottom: (cy + side(3)) * cell,
                };
                found.push(Detection {
                    area,
                    class: best,
                    confidence,
                });
            }
        }
    }
}

/// The average distance, weighted by how likely each one is (softmax).
fn distance(scores: impl Iterator<Item = f32> + Clone) -> f32 {
    let highest = scores.clone().fold(f32::NEG_INFINITY, f32::max);
    let (mut total, mut sum) = (0.0, 0.0);
    for (distance, score) in scores.enumerate() {
        let likelihood = (score - highest).exp();
        total += likelihood;
        sum += likelihood * distance as f32;
    }
    sum / total
}
