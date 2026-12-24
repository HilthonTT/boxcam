use super::Tensor;

/// What a convolution learned during training.
pub struct Conv {
    pub outputs: usize,
    pub inputs: usize,
    /// The filter covers `kernel` x `kernel` pixels.
    pub kernel: usize,
    pub weights: Vec<f32>,
    pub bias: Vec<f32>,
}

impl Conv {
    /// Slides the filters over the input. Each output pixel is a weighted sum
    /// of the input pixels around it. A stride of 2 halves the resolution.
    pub fn run(&self, input: &Tensor, stride: usize) -> Tensor {
        assert_eq!(input.channels, self.inputs, "wrong number of channels");
        let k = self.kernel;
        // A border of zeros lets the filter reach the edges.
        let input = &pad(input, k / 2);
        let height = (input.height - k) / stride + 1;
        let width = (input.width - k) / stride + 1;
        let mut output = Tensor::zeros(self.outputs, height, width);

        // Every output channel is independent, so share them among CPU cores.
        let cores = std::thread::available_parallelism().map_or(1, |n| n.get());
        let per_core = self.outputs.div_ceil(cores);
        std::thread::scope(|scope| {
            for (job, chunk) in output
                .data
                .chunks_mut(per_core * height * width)
                .enumerate()
            {
                scope.spawn(move || {
                    for (i, channel) in chunk.chunks_mut(height * width).enumerate() {
                        self.one_output(job * per_core + i, input, stride, width, channel);
                    }
                });
            }
        });
        output
    }

    fn one_output(&self, o: usize, input: &Tensor, stride: usize, width: usize, out: &mut [f32]) {
        let k = self.kernel;
        for (y, out_row) in out.chunks_mut(width).enumerate() {
            out_row.fill(self.bias[o]);
            for i in 0..self.inputs {
                for ky in 0..k {
                    let start = ((o * self.inputs + i) * k + ky) * k;
                    let weights = &self.weights[start..start + k];
                    add_row(out_row, input.row(i, y * stride + ky), weights, stride);
                }
            }
        }
    }
}

/// Adds one row of the filter to one output row. Nearly all the time goes
/// here, so the common case (stride 1) has its own fast versions.
fn add_row(out: &mut [f32], input: &[f32], weights: &[f32], stride: usize) {
    match (stride, weights) {
        (1, &[w]) => {
            for (o, a) in out.iter_mut().zip(input) {
                *o += w * a;
            }
        }
        (1, &[w0, w1, w2]) => {
            let neighbours = input.iter().zip(&input[1..]).zip(&input[2..]);
            for (o, ((a, b), c)) in out.iter_mut().zip(neighbours) {
                *o += w0 * a + w1 * b + w2 * c;
            }
        }
        _ => {
            for (o, pixels) in out
                .iter_mut()
                .zip(input.windows(weights.len()).step_by(stride))
            {
                *o += pixels.iter().zip(weights).map(|(p, w)| p * w).sum::<f32>();
            }
        }
    }
}

fn pad(input: &Tensor, border: usize) -> Tensor {
    let (height, width) = (input.height + 2 * border, input.width + 2 * border);
    let mut padded = Tensor::zeros(input.channels, height, width);
    for c in 0..input.channels {
        for y in 0..input.height {
            let start = (c * height + y + border) * width + border;
            padded.data[start..start + input.width].copy_from_slice(input.row(c, y));
        }
    }
    padded
}
