use crate::Result;
use crate::nn::{Conv, Tensor, add, max_pool, silu};
use crate::onnx::Weights;

/// "C2f": looks for patterns in several steps and remembers every one of them.
pub struct Block {
    enter: Conv,
    steps: Vec<(Conv, Conv)>,
    merge: Conv,
    /// Whether each step adds to its input instead of replacing it.
    shortcut: bool,
}

impl Block {
    pub fn load(w: &Weights, layer: usize, shortcut: bool) -> Result<Self> {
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

    pub fn run(&self, input: &Tensor) -> Tensor {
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
pub struct Pyramid {
    shrink: Conv,
    merge: Conv,
}

impl Pyramid {
    pub fn load(w: &Weights, layer: usize) -> Result<Self> {
        Ok(Self {
            shrink: w.conv(&format!("model.{layer}.cv1.conv"))?,
            merge: w.conv(&format!("model.{layer}.cv2.conv"))?,
        })
    }

    pub fn run(&self, input: &Tensor) -> Tensor {
        let a = silu(self.shrink.run(input, 1));
        let b = max_pool(&a);
        let c = max_pool(&b);
        let d = max_pool(&c);
        silu(self.merge.run(&Tensor::concat(&[&a, &b, &c, &d]), 1))
    }
}
