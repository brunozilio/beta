use super::block::{Block, MODEL, linear, padded};
use super::mel::{BANDS, Features};
use crate::conv::Conv;
use crate::ops::{self, over, words};
use crate::tensor::{Machine, Run, Tensor};
use crate::weights::Weights;

const LAYERS: usize = 24;
const CHANNELS: usize = 256;
const KERNEL: [usize; 4] = [CHANNELS, 3, 3, 1];
const LAST_BANDS: usize = BANDS / 8;
pub const MOST_FRAMES: usize = 512;

struct Plane {
    weight: Tensor,
    bias: Tensor,
}

impl Plane {
    fn load(machine: &Machine, weights: &Weights, at: usize) -> Result<Self, String> {
        let name = format!("encoder.pre_encode.conv.{at}");
        let weight = weights.shaped(&format!("{name}.weight"), &KERNEL)?;
        let bias = weights.shaped(&format!("{name}.bias"), &[CHANNELS])?;
        Ok(Plane {
            weight: machine.raw(&weight)?,
            bias: padded(machine, &bias)?,
        })
    }

    fn run(
        &self,
        run: &Run,
        x: &Tensor,
        kernel: &str,
        sides: [usize; 2],
    ) -> Result<Tensor, String> {
        let [times, bands] = sides;
        let (out_times, out_bands) = (times.div_ceil(2), bands.div_ceil(2));
        let rows = out_times * out_bands;
        let y = run.blank(rows, CHANNELS)?;
        let values = words(&[times, bands, CHANNELS, out_times, out_bands]);
        let tensors = [x, &self.weight, &self.bias, &y];
        run.call(over(kernel, rows, CHANNELS), &tensors, &values)?;
        Ok(y)
    }
}

pub struct Encoder {
    first: Plane,
    planes: [Plane; 2],
    mixes: [Conv; 2],
    out: Conv,
    blocks: Vec<Block>,
}

fn mix(machine: &Machine, weights: &Weights, at: usize) -> Result<Conv, String> {
    let name = format!("encoder.pre_encode.conv.{at}");
    linear(machine, weights, &name, [CHANNELS; 2])
}

pub fn places(frames: usize) -> Vec<f32> {
    let rows = 2 * frames - 1;
    let mut values = vec![0.0; rows * MODEL];
    for row in 0..rows {
        let position = frames as f32 - 1.0 - row as f32;
        for pair in 0..MODEL / 2 {
            let rate = (2.0 * pair as f32 * -(10_000f32.ln() / MODEL as f32)).exp();
            let angle = position * rate;
            values[row * MODEL + 2 * pair] = angle.sin();
            values[row * MODEL + 2 * pair + 1] = angle.cos();
        }
    }
    values
}

impl Encoder {
    pub fn load(machine: &Machine, weights: &Weights) -> Result<Self, String> {
        let blocks = (0..LAYERS)
            .map(|layer| Block::load(machine, weights, &format!("encoder.layers.{layer}")))
            .collect::<Result<_, _>>()?;
        Ok(Encoder {
            first: Plane::load(machine, weights, 0)?,
            planes: [
                Plane::load(machine, weights, 2)?,
                Plane::load(machine, weights, 5)?,
            ],
            mixes: [mix(machine, weights, 3)?, mix(machine, weights, 6)?],
            out: linear(
                machine,
                weights,
                "encoder.pre_encode.out",
                [MODEL, CHANNELS * LAST_BANDS],
            )?,
            blocks,
        })
    }

    pub fn frames(features: usize) -> usize {
        features.div_ceil(2).div_ceil(2).div_ceil(2)
    }

    fn shrunk(&self, run: &Run, features: &Tensor) -> Result<Tensor, String> {
        let mut times = features.rows;
        let mut x = self
            .first
            .run(run, features, "plane_first", [times, BANDS])?;
        let mut bands = BANDS.div_ceil(2);
        times = times.div_ceil(2);
        for (plane, mix) in self.planes.iter().zip(&self.mixes) {
            let spread = plane.run(run, &x, "plane_each", [times, bands])?;
            (times, bands) = (times.div_ceil(2), bands.div_ceil(2));
            x = ops::leaky(run, &mix.same(run, &spread, 1)?, 0.0)?;
        }
        let flat = run.blank(times, CHANNELS * bands)?;
        let values = words(&[times, bands, CHANNELS]);
        run.call(
            over("planes_flat", times, CHANNELS * bands),
            &[&x, &flat],
            &values,
        )?;
        self.out.same(run, &flat, 1)
    }

    pub fn run(&self, machine: &Machine, features: &Features) -> Result<Tensor, String> {
        let frames = Encoder::frames(features.frames);
        if frames == 0 || frames > MOST_FRAMES {
            return Err(format!(
                "{} frames of sound cannot be heard at once; the most is {}",
                features.frames,
                MOST_FRAMES * 8
            ));
        }
        let mel = machine.tensor(&features.values, features.frames, BANDS)?;
        let places = machine.tensor(&places(frames), 2 * frames - 1, MODEL)?;
        let run = machine.run()?;
        let mut x = self.shrunk(&run, &mel)?;
        for block in &self.blocks {
            x = block.run(&run, &x, &places)?;
        }
        run.finish()?;
        Ok(x)
    }
}
