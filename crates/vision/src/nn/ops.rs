//! The steps between convolutions.

use super::Tensor;

/// Squeezes any number into the range 0 to 1.
pub fn sigmoid(x: f32) -> f32 {
    1.0 / (1.0 + (-x).exp())
}

/// The activation: lets positive values through and mutes negative ones.
/// Without it, all layers together could only do what one layer can.
pub fn silu(mut t: Tensor) -> Tensor {
    t.data.iter_mut().for_each(|x| *x *= sigmoid(*x));
    t
}

pub fn add(mut a: Tensor, b: &Tensor) -> Tensor {
    assert_eq!(
        (a.channels, a.height, a.width),
        (b.channels, b.height, b.width),
        "cannot add tensors of different shapes"
    );
    a.data.iter_mut().zip(&b.data).for_each(|(x, y)| *x += y);
    a
}

/// Doubles the resolution by repeating every pixel.
pub fn upsample(input: &Tensor) -> Tensor {
    let mut output = Tensor::zeros(input.channels, input.height * 2, input.width * 2);
    for (y, row) in output.data.chunks_mut(input.width * 2).enumerate() {
        let source = input.row(y / 2 / input.height, y / 2 % input.height);
        for (x, value) in row.iter_mut().enumerate() {
            *value = source[x / 2];
        }
    }
    output
}

/// Replaces each pixel by the largest value in the 5x5 area around it.
pub fn max_pool(input: &Tensor) -> Tensor {
    const REACH: usize = 2;
    let mut output = Tensor::zeros(input.channels, input.height, input.width);
    for (i, value) in output.data.iter_mut().enumerate() {
        let x = i % input.width;
        let y = i / input.width % input.height;
        let c = i / input.width / input.height;

        *value = f32::NEG_INFINITY;
        for yy in y.saturating_sub(REACH)..(y + REACH + 1).min(input.height) {
            for xx in x.saturating_sub(REACH)..(x + REACH + 1).min(input.width) {
                *value = value.max(input.at(c, yy, xx));
            }
        }
    }
    output
}
