//! Reads the trained numbers out of an .onnx file.
//!
//! ONNX files use Google's "protobuf" format: a list of numbered fields, some
//! of which contain more fields. We only need the path model > graph > tensors.

use crate::nn::Conv;
use std::collections::HashMap;
use std::path::Path;

use crate::Result;

pub struct Weights {
    tensors: HashMap<String, (Vec<usize>, Vec<f32>)>,
}

impl Weights {
    pub fn load(path: &Path) -> Result<Self> {
        let file = std::fs::read(path).map_err(|e| {
            format!(
                "Cannot open {}: {e} (see README.md for how to get the model)",
                path.display()
            )
        })?;
        Self::parse(&file).map_err(|e| format!("Cannot read {}: {e}", path.display()).into())
    }

    fn parse(file: &[u8]) -> Result<Self> {
        const GRAPH: u64 = 7;
        const TENSOR: u64 = 5;
        let mut tensors = HashMap::new();
        for (_, graph) in fields(file)?.into_iter().filter(|f| f.0 == GRAPH) {
            for (_, tensor) in fields(graph.bytes()?)?
                .into_iter()
                .filter(|f| f.0 == TENSOR)
            {
                if let Some((name, shape, values)) = read_tensor(tensor.bytes()?)? {
                    tensors.insert(name, (shape, values));
                }
            }
        }
        Ok(Self { tensors })
    }

    pub fn has(&self, layer: &str) -> bool {
        self.tensors.contains_key(&format!("{layer}.weight"))
    }

    pub fn conv(&self, layer: &str) -> Result<Conv> {
        let get = |kind: &str| {
            let name = format!("{layer}.{kind}");
            self.tensors
                .get(&name)
                .ok_or(format!("{name} is missing; is this a YOLOv8 model?"))
        };
        let (shape, weights) = get("weight")?;
        let (_, bias) = get("bias")?;
        let &[outputs, inputs, kernel, kernel_width] = shape.as_slice() else {
            return Err(format!("{layer} is not a convolution").into());
        };
        if kernel != kernel_width
            || weights.len() != outputs * inputs * kernel * kernel
            || bias.len() != outputs
        {
            return Err(format!("{layer} has an unexpected shape").into());
        }
        Ok(Conv {
            outputs,
            inputs,
            kernel,
            weights: weights.clone(),
            bias: bias.clone(),
        })
    }
}

/// A name, a shape and the numbers themselves.
type NamedTensor = (String, Vec<usize>, Vec<f32>);

/// Returns nothing for tensors that aren't ordinary 32-bit numbers.
fn read_tensor(bytes: &[u8]) -> Result<Option<NamedTensor>> {
    const FLOAT32: u64 = 1;
    let (mut name, mut shape, mut kind) = (String::new(), Vec::new(), 0);
    let mut data = Vec::new();

    for (number, value) in fields(bytes)? {
        match (number, value) {
            (1, Value::Number(size)) => shape.push(size as usize),
            // Sizes can also be packed together in one field.
            (1, Value::Bytes(mut packed)) => {
                while !packed.is_empty() {
                    shape.push(number_from(&mut packed)? as usize);
                }
            }
            (2, Value::Number(n)) => kind = n,
            // The numbers are in field 4 or field 9, depending on who wrote the
            // file. Both hold the same little-endian bytes.
            (4 | 9, Value::Bytes(bytes)) => data.extend_from_slice(bytes),
            (8, Value::Bytes(text)) => name = String::from_utf8_lossy(text).into_owned(),
            _ => {}
        }
    }

    if kind != FLOAT32 {
        return Ok(None);
    }

    let values = data
        .as_chunks()
        .0
        .iter()
        .map(|bytes| f32::from_le_bytes(*bytes));

    Ok(Some((name, shape, values.collect())))
}

enum Value<'a> {
    Number(u64),
    Bytes(&'a [u8]),
}

impl<'a> Value<'a> {
    fn bytes(&self) -> Result<&'a [u8]> {
        match self {
            Value::Bytes(bytes) => Ok(bytes),
            Value::Number(_) => Err("not a valid ONNX file".into()),
        }
    }
}

fn fields(mut bytes: &[u8]) -> Result<Vec<(u64, Value<'_>)>> {
    let mut found = Vec::new();
    while !bytes.is_empty() {
        let key = number_from(&mut bytes)?;
        let value = match key & 7 {
            0 => Value::Number(number_from(&mut bytes)?),
            1 => Value::Bytes(take(&mut bytes, 8)?),
            2 => {
                let length = number_from(&mut bytes)? as usize;
                Value::Bytes(take(&mut bytes, length)?)
            }
            5 => Value::Bytes(take(&mut bytes, 4)?),
            _ => return Err("not a valid ONNX file".into()),
        };
        found.push((key >> 3, value));
    }

    Ok(found)
}

fn take<'a>(bytes: &mut &'a [u8], length: usize) -> Result<&'a [u8]> {
    if length > bytes.len() {
        return Err("the file is cut off or not ONNX file".into());
    }
    let (taken, rest) = bytes.split_at(length);
    *bytes = rest;
    Ok(taken)
}

/// Protobuf numbers use 7 bits per byte; the 8th says "more to come".
fn number_from(bytes: &mut &[u8]) -> Result<u64> {
    let mut number = 0;
    for shift in (0..64).step_by(7) {
        let byte = take(bytes, 1)?[0];
        number |= u64::from(byte & 127) << shift;
        if byte < 128 {
            return Ok(number);
        }
    }

    Err("not a valid ONNX file".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_numbers_from_either_field() {
        let numbers: Vec<u8> = [1.5f32, -2.0]
            .iter()
            .flat_map(|n| n.to_le_bytes())
            .collect();
        for field in [4u8, 9] {
            // Shape [2], kind float32, name "x", then 8 bytes of numbers.
            let mut tensor = vec![1 << 3, 2, 2 << 3, 1, (8 << 3) | 2, 1, b'x'];
            tensor.extend([(field << 3) | 2, 8]);
            tensor.extend(&numbers);
            let expected = ("x".to_string(), vec![2], vec![1.5, -2.0]);
            assert_eq!(read_tensor(&tensor).unwrap(), Some(expected));
        }
    }
}
