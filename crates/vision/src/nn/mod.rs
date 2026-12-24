//! The building blocks of a neural network.

#[cfg(target_arch = "x86_64")]
mod avx2;
mod conv;
mod ops;
mod tensor;

pub use conv::Conv;
pub use ops::{add, max_pool, sigmoid, upsample};
pub use tensor::Tensor;
