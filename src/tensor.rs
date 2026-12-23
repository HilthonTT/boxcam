#[derive(Clone, Debug, PartialEq)]
pub struct Tensor {
    pub channels: usize,
    pub height: usize,
    pub width: usize,
    /// Channel by channel, row by row.
    pub data: Vec<f32>,
}

impl Tensor {
    pub fn zeros(channels: usize, height: usize, width: usize) -> Self {
        Self {
            channels,
            height,
            width,
            data: vec![0.0; channels * height * width],
        }
    }

    pub fn at(&self, channel: usize, y: usize, x: usize) -> f32 {
        let start = (channel * self.height + y) * self.width;
        self.data[start + x]
    }

    pub fn row(&self, channel: usize, y: usize) -> &[f32] {
        let start = (channel * self.height + y) * self.width;
        &self.data[start..start + self.width]
    }

    pub fn split(&self) -> (Tensor, Tensor) {
        let half = self.channels / 2;
        let (first, second) = self.data.split_at(half * self.height * self.width);
        let part = |data: &[f32]| Tensor {
            channels: half,
            data: data.to_vec(),
            ..*self
        };
        (part(first), part(second))
    }

    pub fn concat(parts: &[&Tensor]) -> Tensor {
        Tensor {
            channels: parts.iter().map(|t| t.channels).sum(),
            height: parts[0].height,
            width: parts[0].width,
            data: parts.iter().flat_map(|t| t.data.iter().copied()).collect(),
        }
    }
}
