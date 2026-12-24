//! The heart of the convolution for x86 CPUs with AVX2 and FMA, which is nearly
//! all of them since 2013. These instructions multiply and add eight numbers at
//! once.

use super::conv::Filters;
use std::arch::x86_64::*;

/// How many numbers fit in one register.
pub const LANES: usize = 8;

/// See `weighted_sums` in conv.rs. Rows must be at least [`LANES`] wide.
#[target_feature(enable = "avx2,fma")]
pub fn weighted_sums(
    filters: &Filters,
    sources: &[&[f32]],
    out: &mut [f32],
    distance: usize,
    width: usize,
) {
    assert!(width >= LANES);
    let mut packed = Vec::with_capacity(sources.len() * 3);
    let mut x = 0;
    while x + 3 * LANES <= width {
        column::<3>(filters, sources, &mut packed, out, distance, x);
        x += 3 * LANES;
    }
    while x + LANES <= width {
        column::<1>(filters, sources, &mut packed, out, distance, x);
        x += LANES;
    }
    if x < width {
        // Computes a few pixels twice, which is faster than one at a time.
        column::<1>(filters, sources, &mut packed, out, distance, width - LANES);
    }
}

/// Fills `REGISTERS` * [`LANES`] pixels, starting at `x`, of every output.
#[target_feature(enable = "avx2,fma")]
fn column<const REGISTERS: usize>(
    filters: &Filters,
    sources: &[&[f32]],
    packed: &mut Vec<__m256>,
    out: &mut [f32],
    distance: usize,
    x: usize,
) {
    // The sources are far apart in memory, which is slow to read. Every output
    // needs the same pixels, so first put them next to each other.
    packed.clear();
    for source in sources {
        let source = &source[x..][..REGISTERS * LANES];
        for r in 0..REGISTERS {
            // SAFETY: `source` holds REGISTERS * LANES numbers.
            packed.push(unsafe { _mm256_loadu_ps(source.as_ptr().add(r * LANES)) });
        }
    }
    let (packed, _) = packed.as_chunks::<REGISTERS>();

    let count = filters.bias.len();
    let mut o = 0;
    while o + 4 <= count {
        tile::<4, REGISTERS>(filters, o, packed, &mut out[o * distance + x..], distance);
        o += 4;
    }
    while o < count {
        tile::<1, REGISTERS>(filters, o, packed, &mut out[o * distance + x..], distance);
        o += 1;
    }
}

/// Four outputs of three registers each, plus the registers for the pixels and
/// the weight, is what fits in the CPU's sixteen registers. So the sums are only
/// written to memory once, at the end.
#[target_feature(enable = "avx2,fma")]
fn tile<const OUTPUTS: usize, const REGISTERS: usize>(
    filters: &Filters,
    first: usize,
    packed: &[[__m256; REGISTERS]],
    out: &mut [f32],
    distance: usize,
) {
    let count = packed.len();
    let weights: [&[f32]; OUTPUTS] =
        std::array::from_fn(|o| &filters.weights[(first + o) * count..][..count]);
    let mut sums = [[_mm256_setzero_ps(); REGISTERS]; OUTPUTS];
    for (sums, bias) in sums.iter_mut().zip(&filters.bias[first..]) {
        *sums = [_mm256_set1_ps(*bias); REGISTERS];
    }
    for (s, pixels) in packed.iter().enumerate() {
        for (sums, weights) in sums.iter_mut().zip(&weights) {
            let weight = _mm256_set1_ps(weights[s]);
            for (sum, pixels) in sums.iter_mut().zip(pixels) {
                *sum = _mm256_fmadd_ps(*pixels, weight, *sum);
            }
        }
    }
    for (o, sums) in sums.iter().enumerate() {
        let out = &mut out[o * distance..][..REGISTERS * LANES];
        for (r, sum) in sums.iter().enumerate() {
            // SAFETY: `out` has room for REGISTERS * LANES numbers.
            unsafe { _mm256_storeu_ps(out.as_mut_ptr().add(r * LANES), *sum) };
        }
    }
}
