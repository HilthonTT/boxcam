use crate::boxes::{Detection, Rect};
use crate::labels::COCO;
use crate::network::{Conv, add, max_pool, sigmoid, silu, upsample};
use crate::tensor::Tensor;
use crate::weights::Weights;
use image::RgbImage;

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

pub const INPUT_SIZE: u32 = 640;
/// Each side of a box is predicted as a distribution over 16 distances.
const DISTANCES: usize = 16;

pub struct Engine {
    down: [Conv; 5],
    backbone: [Block; 4],
    pyramid: Pyramid,
    neck: [Block; 4],
    neck_down: [Conv; 2],
    heads: [Head; 3],
}

impl Engine {
    pub fn load(path: &str) -> Result<Self> {
        let w = &Weights::load(path)?;
        // The numbers are the layer numbers used in YOLOv8's own definition.
        let conv = |layer: usize| w.conv(&format!("model.{layer}.conv"));
        Ok(Self {
            down: [conv(0)?, conv(1)?, conv(3)?, conv(5)?, conv(7)?],
            backbone: [
                Block::load(w, 2, true)?,
                Block::load(w, 4, true)?,
                Block::load(w, 6, true)?,
                Block::load(w, 8, true)?,
            ],
            pyramid: Pyramid {
                shrink: w.conv("model.9.cv1.conv")?,
                merge: w.conv("model.9.cv2.conv")?,
            },
            neck: [
                Block::load(w, 12, false)?,
                Block::load(w, 15, false)?,
                Block::load(w, 18, false)?,
                Block::load(w, 21, false)?,
            ],
            neck_down: [conv(16)?, conv(19)?],
            heads: [Head::load(w, 0)?, Head::load(w, 1)?, Head::load(w, 2)?],
        })
    }

    pub fn detect(&self, square: &RgbImage, min_confidence: f32) -> Vec<Detection> {
        let mut found = Vec::new();
        for (head, features) in self.heads.iter().zip(self.features(&to_tensor(square))) {
            head.detect(&features, min_confidence, &mut found);
        }
        found
    }

    /// Turns the photo into three grids of features: 80x80, 40x40 and 20x20.
    fn features(&self, photo: &Tensor) -> [Tensor; 3] {
        let halve = |conv: &Conv, x: &Tensor| silu(conv.run(x, 2));

        // Backbone
        let x = halve(&self.down[0], photo);
        let x = self.backbone[0].run(&halve(&self.down[1], &x));
        let fine = self.backbone[1].run(&halve(&self.down[2], &x));
        let medium = self.backbone[2].run(&halve(&self.down[3], &fine));
        let x = self.backbone[3].run(&halve(&self.down[4], &medium));
        let coarse = self.pyramid.run(&x);

        // Neck: first from coarse to fine, then back again.
        let medium = self.neck[0].run(&Tensor::concat(&[&upsample(&coarse), &medium]));
        let small = self.neck[1].run(&Tensor::concat(&[&upsample(&medium), &fine]));
        let x = halve(&self.neck_down[0], &small);
        let medium = self.neck[2].run(&Tensor::concat(&[&x, &medium]));
        let x = halve(&self.neck_down[1], &medium);
        let large = self.neck[3].run(&Tensor::concat(&[&x, &coarse]));
        [small, medium, large]
    }
}

/// All red values, then green, then blue, scaled from 0-255 to 0-1.
fn to_tensor(square: &RgbImage) -> Tensor {
    let (width, height) = square.dimensions();
    let mut tensor = Tensor::zeros(3, height as usize, width as usize);
    for (channel, plane) in tensor
        .data
        .chunks_mut((width * height) as usize)
        .enumerate()
    {
        for (value, pixel) in plane.iter_mut().zip(square.pixels()) {
            *value = pixel[channel] as f32 / 255.0;
        }
    }
    tensor
}

struct Block {
    enter: Conv,
    steps: Vec<(Conv, Conv)>,
    merge: Conv,
    /// Whether each step adds to its input instead of replacing it.
    shortcut: bool,
}

impl Block {
    fn load(w: &Weights, layer: usize, shortcut: bool) -> Result<Self> {
        let mut steps = Vec::new();
        // Bigger models have more steps, so take as many as the file has.
        while w.has(&format!("model.{layer}.m.{}.cv1.conv", steps.len())) {
            let step = format!("model.{layer}.m.{}", steps.len());
            steps.push((
                w.conv(&format!("{step}.cv1.conv"))?,
                w.conv(&format!("{step}.cv2.conv"))?,
            ));
        }
        Ok(Self {
            enter: w.conv(&format!("model.{layer}.cv1.conv"))?,
            merge: w.conv(&format!("model.{layer}.cv2.conv"))?,
            steps,
            shortcut,
        })
    }

    fn run(&self, input: &Tensor) -> Tensor {
        let (first, second) = silu(self.enter.run(input, 1)).split();
        let mut parts = vec![first, second];
        for (a, b) in &self.steps {
            let previous = &parts[parts.len() - 1];
            let mut next = silu(b.run(&silu(a.run(previous, 1)), 1));
            if self.shortcut {
                next = add(next, previous);
            }
            parts.push(next);
        }
        let parts: Vec<&Tensor> = parts.iter().collect();
        silu(self.merge.run(&Tensor::concat(&parts), 1))
    }
}

/// "SPPF": looks at ever larger areas, to recognise things of any size.
struct Pyramid {
    shrink: Conv,
    merge: Conv,
}

impl Pyramid {
    fn run(&self, input: &Tensor) -> Tensor {
        let a = silu(self.shrink.run(input, 1));
        let b = max_pool(&a);
        let c = max_pool(&b);
        let d = max_pool(&c);
        silu(self.merge.run(&Tensor::concat(&[&a, &b, &c, &d]), 1))
    }
}

/// Predicts, for every grid cell, where a box is and what is in it.
struct Head {
    position: [Conv; 3],
    class: [Conv; 3],
}

impl Head {
    fn load(w: &Weights, size: usize) -> Result<Self> {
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

    fn detect(&self, features: &Tensor, min_confidence: f32, found: &mut Vec<Detection>) {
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
