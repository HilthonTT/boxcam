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
        assert_eq!(
            self.channels % 2,
            0,
            "cannot halve an odd number of channels"
        );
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
        assert!(
            parts
                .iter()
                .all(|t| (t.height, t.width) == (parts[0].height, parts[0].width)),
            "cannot join tensors of different resolutions"
        );
        Tensor {
            channels: parts.iter().map(|t| t.channels).sum(),
            height: parts[0].height,
            width: parts[0].width,
            data: parts
                .iter()
                .map(|t| t.data.as_slice())
                .collect::<Vec<_>>()
                .concat(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn concat_undoes_split() {
        let mut whole = Tensor::zeros(4, 2, 3);
        whole.data = (0..24).map(|i| i as f32).collect();
        let (first, second) = whole.split();
        assert_eq!(Tensor::concat(&[&first, &second]), whole);
    }

    #[test]
    #[should_panic(expected = "different resolutions")]
    fn concat_rejects_different_resolutions() {
        Tensor::concat(&[&Tensor::zeros(1, 2, 2), &Tensor::zeros(1, 3, 3)]);
    }

    #[test]
    #[should_panic(expected = "odd number of channels")]
    fn split_rejects_odd_channels() {
        Tensor::zeros(3, 2, 2).split();
    }
}
