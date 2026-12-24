use super::{Tensor, ops};
use rayon::prelude::*;
use std::borrow::Cow;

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
        self.run_then(input, stride, |_| {})
    }

    /// Like [`Conv::run`], followed by the activation.
    pub fn run_silu(&self, input: &Tensor, stride: usize) -> Tensor {
        self.run_then(input, stride, ops::silu)
    }

    /// `finish` is applied to every row while it is still in the CPU's cache.
    fn run_then(&self, input: &Tensor, stride: usize, finish: fn(&mut [f32])) -> Tensor {
        assert_eq!(input.channels, self.inputs, "wrong number of channels");
        // A border of zeros lets the filter reach the edges.
        let border = self.kernel / 2;
        let height = (input.height + 2 * border - self.kernel) / stride + 1;
        let width = (input.width + 2 * border - self.kernel) / stride + 1;
        let input = &Padded::new(input, border, stride);
        let mut output = Tensor::zeros(self.outputs, height, width);

        // Every output channel is independent, so share them among CPU cores, in
        // groups of four because the fastest code handles that many at once.
        let per_job = self
            .outputs
            .div_ceil(rayon::current_num_threads())
            .next_multiple_of(4);
        output
            .data
            .par_chunks_mut(per_job * height * width)
            .enumerate()
            .for_each(|(job, channels)| {
                self.some_outputs(job * per_job, input, height, width, channels, finish);
            });
        output
    }

    /// Fills `channels`, which starts at output channel `first`.
    fn some_outputs(
        &self,
        first: usize,
        input: &Padded,
        height: usize,
        width: usize,
        channels: &mut [f32],
        finish: fn(&mut [f32]),
    ) {
        let filter = self.inputs * self.kernel * self.kernel;
        let count = channels.len() / (height * width);
        let filters = Filters {
            bias: &self.bias[first..][..count],
            weights: &self.weights[first * filter..][..count * filter],
        };
        let mut sources = Vec::with_capacity(filter);
        for y in 0..height {
            // The same input rows are used for every output, so find them once.
            sources.clear();
            for i in 0..self.inputs {
                for ky in 0..self.kernel {
                    for kx in 0..self.kernel {
                        sources.push(input.row(i, y * input.stride + ky, kx, width));
                    }
                }
            }
            weighted_sums(
                &filters,
                &sources,
                &mut channels[y * width..],
                height * width,
                width,
            );
            for channel in channels.chunks_mut(height * width) {
                finish(&mut channel[y * width..][..width]);
            }
        }
    }
}

/// The input with a border of zeros. Every row is stored as `stride` shorter
/// rows: with a stride of 2, first all even pixels and then all odd ones. That
/// way the pixels that one weight is multiplied with are always neighbours in
/// memory, which lets the CPU handle eight of them at once.
struct Padded<'a> {
    data: Cow<'a, [f32]>,
    height: usize,
    stride: usize,
    /// Length of each of the shorter rows.
    length: usize,
}

impl<'a> Padded<'a> {
    fn new(input: &'a Tensor, border: usize, stride: usize) -> Self {
        if (border, stride) == (0, 1) {
            // Already in the right order, so there is no need for a copy.
            return Self {
                data: Cow::Borrowed(&input.data),
                height: input.height,
                stride,
                length: input.width,
            };
        }
        let height = input.height + 2 * border;
        let length = (input.width + 2 * border).div_ceil(stride);
        let row_size = length * stride;
        let mut data = vec![0.0; input.channels * height * row_size];
        data.par_chunks_mut(height * row_size)
            .enumerate()
            .for_each(|(c, channel)| {
                let rows = channel.chunks_mut(row_size).skip(border);
                for (y, row) in rows.take(input.height).enumerate() {
                    let pixels = input.row(c, y);
                    // The input pixels that end up in the short row at `phase`.
                    for (phase, short) in row.chunks_mut(length).enumerate() {
                        // The first of them that isn't part of the border.
                        let skip = border.saturating_sub(phase).div_ceil(stride);
                        let first = skip * stride + phase - border;
                        let values = pixels[first..].iter().step_by(stride);
                        for (slot, value) in short[skip..].iter_mut().zip(values) {
                            *slot = *value;
                        }
                    }
                }
            });
        Self {
            data: Cow::Owned(data),
            height,
            stride,
            length,
        }
    }

    /// The pixels x, x + stride, x + 2 * stride, ... of a row.
    fn row(&self, channel: usize, y: usize, x: usize, width: usize) -> &[f32] {
        let row = (channel * self.height + y) * self.stride + x % self.stride;
        &self.data[row * self.length + x / self.stride..][..width]
    }
}

pub(super) struct Filters<'a> {
    /// One per output.
    pub bias: &'a [f32],
    /// For every output, one per source.
    pub weights: &'a [f32],
}

/// Fills one row of every output with the weighted sum of all sources. The
/// rows start `distance` apart in `out`. Nearly all the time goes here.
fn weighted_sums(
    filters: &Filters,
    sources: &[&[f32]],
    out: &mut [f32],
    distance: usize,
    width: usize,
) {
    #[cfg(target_arch = "x86_64")]
    if width >= super::avx2::LANES
        && is_x86_feature_detected!("avx2")
        && is_x86_feature_detected!("fma")
    {
        // SAFETY: the CPU has the instructions, as checked just above.
        unsafe { super::avx2::weighted_sums(filters, sources, out, distance, width) };
        return;
    }
    portable_weighted_sums(filters, sources, out, distance, width);
}

/// Works on every CPU. Handling four sources per pass means reading and
/// writing `out` less often.
fn portable_weighted_sums(
    filters: &Filters,
    sources: &[&[f32]],
    out: &mut [f32],
    distance: usize,
    width: usize,
) {
    let (groups, rest) = sources.as_chunks::<4>();
    for (o, bias) in filters.bias.iter().enumerate() {
        let row = &mut out[o * distance..][..width];
        row.fill(*bias);
        let weights = &filters.weights[o * sources.len()..][..sources.len()];
        let (group_weights, rest_weights) = weights.as_chunks::<4>();
        for (group, [w0, w1, w2, w3]) in groups.iter().zip(group_weights) {
            let [a, b, c, d] = group.map(|source| &source[..width]);
            for x in 0..width {
                row[x] += a[x] * w0 + b[x] * w1 + c[x] * w2 + d[x] * w3;
            }
        }
        for (source, weight) in rest.iter().zip(rest_weights) {
            for (sum, pixel) in row.iter_mut().zip(*source) {
                *sum += pixel * weight;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The definition of a convolution, written as simply as possible.
    fn reference(conv: &Conv, input: &Tensor, stride: usize) -> Vec<f32> {
        let (k, border) = (conv.kernel, conv.kernel / 2);
        let size = |length: usize| (length + 2 * border - k) / stride + 1;
        let mut output = Vec::new();
        for o in 0..conv.outputs {
            for y in 0..size(input.height) {
                for x in 0..size(input.width) {
                    let mut sum = conv.bias[o];
                    for i in 0..conv.inputs {
                        for ky in 0..k {
                            for kx in 0..k {
                                let (py, px) = (y * stride + ky, x * stride + kx);
                                let inside = (border..border + input.height).contains(&py)
                                    && (border..border + input.width).contains(&px);
                                if inside {
                                    sum += input.at(i, py - border, px - border)
                                        * conv.weights[((o * conv.inputs + i) * k + ky) * k + kx];
                                }
                            }
                        }
                    }
                    output.push(sum);
                }
            }
        }
        output
    }

    #[test]
    fn matches_the_definition() {
        // Numbers without a pattern, but the same in every run.
        let numbers = |count: usize| -> Vec<f32> {
            (0..count)
                .map(|i| (i * 7919 % 101) as f32 / 50.0 - 1.0)
                .collect()
        };
        for (kernel, stride) in [(1, 1), (3, 1), (3, 2)] {
            for (height, width) in [(8, 8), (5, 21), (7, 6), (2, 70)] {
                let (inputs, outputs) = (3, 5);
                let conv = Conv {
                    outputs,
                    inputs,
                    kernel,
                    weights: numbers(outputs * inputs * kernel * kernel),
                    bias: numbers(outputs),
                };
                let mut input = Tensor::zeros(inputs, height, width);
                input.data = numbers(inputs * height * width);

                let result = conv.run(&input, stride);
                let expected = reference(&conv, &input, stride);
                assert_eq!(result.data.len(), expected.len());
                for (a, b) in result.data.iter().zip(&expected) {
                    assert!((a - b).abs() < 1e-4, "{a} is not {b}");
                }
            }
        }
    }

    #[test]
    fn fast_and_portable_code_agree() {
        let (sources, width, outputs) = (9, 45, 6);
        let numbers = |count: usize| -> Vec<f32> {
            (0..count)
                .map(|i| (i * 7919 % 101) as f32 / 50.0 - 1.0)
                .collect()
        };
        let pixels = numbers(sources * width);
        let rows: Vec<&[f32]> = pixels.chunks(width).collect();
        let (bias, weights) = (numbers(outputs), numbers(outputs * sources));
        let filters = Filters {
            bias: &bias,
            weights: &weights,
        };
        let mut fast = vec![0.0; outputs * width];
        let mut portable = fast.clone();
        weighted_sums(&filters, &rows, &mut fast, width, width);
        portable_weighted_sums(&filters, &rows, &mut portable, width, width);
        for (a, b) in fast.iter().zip(&portable) {
            assert!((a - b).abs() < 1e-4, "{a} is not {b}");
        }
    }
}
