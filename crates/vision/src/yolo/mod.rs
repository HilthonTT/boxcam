//! YOLOv8, the network that finds the objects.

mod blocks;
mod head;

use crate::Result;
use crate::nn::{Conv, Tensor, upsample};
use crate::onnx::Weights;
use blocks::{Block, Pyramid};
use boxcam_core::Detection;
use head::Head;
use image::RgbImage;
use std::path::Path;

pub struct Yolo {
    down: [Conv; 5],
    backbone: [Block; 4],
    pyramid: Pyramid,
    neck: [Block; 4],
    neck_down: [Conv; 2],
    heads: [Head; 3],
}

impl Yolo {
    pub fn load(path: &Path) -> Result<Self> {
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
            pyramid: Pyramid::load(w, 9)?,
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

    /// The width and height of `photo` must be multiples of 32.
    pub fn detect(&self, photo: &RgbImage, min_confidence: f32) -> Vec<Detection> {
        let mut found = Vec::new();
        for (head, features) in self.heads.iter().zip(self.features(&to_tensor(photo))) {
            let cell = photo.width() as f32 / features.width as f32;
            head.detect(&features, cell, min_confidence, &mut found);
        }
        found
    }

    /// Turns the photo into three grids of features, with cells of 8, 16 and 32
    /// pixels: small cells for small objects, and big ones for big objects.
    fn features(&self, photo: &Tensor) -> [Tensor; 3] {
        let halve = |conv: &Conv, x: &Tensor| conv.run_silu(x, 2);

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
fn to_tensor(photo: &RgbImage) -> Tensor {
    let (width, height) = photo.dimensions();
    let mut tensor = Tensor::zeros(3, height as usize, width as usize);
    for (channel, plane) in tensor
        .data
        .chunks_mut((width * height) as usize)
        .enumerate()
    {
        for (value, pixel) in plane.iter_mut().zip(photo.pixels()) {
            *value = pixel[channel] as f32 / 255.0;
        }
    }
    tensor
}
