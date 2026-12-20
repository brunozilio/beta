use crate::conv::{Conv, Layout};
use crate::ops::{self, LANES, over, words};
use crate::tensor::{Machine, Run, Tensor, wide};
use crate::weights::Weights;
use apple::gpu::Work;

pub const MODEL: usize = 1024;
const HEADS: usize = 8;
const WIDTH: usize = 9;
const LEAST: f32 = 1e-5;
const INNER: usize = 4 * MODEL;

pub fn linear(
    machine: &Machine,
    weights: &Weights,
    name: &str,
    sides: [usize; 2],
) -> Result<Conv, String> {
    let found = weights.array(&format!("{name}.weight"))?;
    if found.values.len() != sides[0] * sides[1] {
        return Err(format!(
            "{name} is {:?}, not {sides:?}; download the hearing model again",
            found.shape
        ));
    }
    let held = format!("{name}.bias");
    let bias = match weights.has(&held) {
        true => weights.shaped(&held, &[sides[0]])?,
        false => Vec::new(),
    };
    Conv::made(machine, (&found.values, &sides), &bias, Layout::Plain)
        .map_err(|error| format!("{name}: {error}"))
}

pub fn padded(machine: &Machine, values: &[f32]) -> Result<Tensor, String> {
    let mut held = values.to_vec();
    held.resize(wide(values.len()), 0.0);
    machine.raw(&held)
}

struct Norm {
    scale: Tensor,
    shift: Tensor,
}

impl Norm {
    fn load(machine: &Machine, weights: &Weights, name: &str) -> Result<Self, String> {
        let scale = weights.shaped(&format!("{name}.weight"), &[MODEL])?;
        let shift = weights.shaped(&format!("{name}.bias"), &[MODEL])?;
        Ok(Norm {
            scale: padded(machine, &scale)?,
            shift: padded(machine, &shift)?,
        })
    }

    fn run(&self, run: &Run, x: &Tensor) -> Result<Tensor, String> {
        ops::layer_norm(run, x, (&self.scale, &self.shift), LEAST)
    }
}

struct Forward {
    norm: Norm,
    up: Conv,
    down: Conv,
}

impl Forward {
    fn load(machine: &Machine, weights: &Weights, name: &str, at: &str) -> Result<Self, String> {
        Ok(Forward {
            norm: Norm::load(machine, weights, &format!("{at}.norm_{name}"))?,
            up: linear(
                machine,
                weights,
                &format!("{at}.{name}.linear1"),
                [INNER, MODEL],
            )?,
            down: linear(
                machine,
                weights,
                &format!("{at}.{name}.linear2"),
                [MODEL, INNER],
            )?,
        })
    }

    fn run(&self, run: &Run, x: &Tensor) -> Result<Tensor, String> {
        let inner = self.up.same(run, &self.norm.run(run, x)?, 1)?;
        let out = self.down.same(run, &ops::silu(run, &inner)?, 1)?;
        ops::mix(run, (1.0, x), (0.5, &out), x.rows)
    }
}

struct Attention {
    norm: Norm,
    asked: Conv,
    keys: Conv,
    values: Conv,
    places: Conv,
    out: Conv,
    content: Tensor,
    position: Tensor,
}

impl Attention {
    fn load(machine: &Machine, weights: &Weights, at: &str) -> Result<Self, String> {
        let part = |name: &str| {
            linear(
                machine,
                weights,
                &format!("{at}.self_attn.{name}"),
                [MODEL; 2],
            )
        };
        let bias = |name: &str| {
            let values =
                weights.shaped(&format!("{at}.self_attn.{name}"), &[HEADS, MODEL / HEADS])?;
            padded(machine, &values)
        };
        Ok(Attention {
            norm: Norm::load(machine, weights, &format!("{at}.norm_self_att"))?,
            asked: part("linear_q")?,
            keys: part("linear_k")?,
            values: part("linear_v")?,
            places: part("linear_pos")?,
            out: part("linear_out")?,
            content: bias("pos_bias_u")?,
            position: bias("pos_bias_v")?,
        })
    }

    fn run(&self, run: &Run, x: &Tensor, places: &Tensor) -> Result<Tensor, String> {
        let seen = self.norm.run(run, x)?;
        let q = self.asked.same(run, &seen, 1)?;
        let k = self.keys.same(run, &seen, 1)?;
        let v = self.values.same(run, &seen, 1)?;
        let far = self.places.same(run, places, 1)?;
        let y = run.blank(x.rows, MODEL)?;
        let work = Work {
            kernel: "relative",
            groups: [HEADS, x.rows],
            threads: [LANES, 1],
        };
        let tensors = [&q, &k, &v, &far, &self.content, &self.position, &y];
        run.call(work, &tensors, &words(&[x.rows, MODEL, HEADS]))?;
        let out = self.out.same(run, &y, 1)?;
        ops::mix(run, (1.0, x), (1.0, &out), x.rows)
    }
}

struct Convolution {
    norm: Norm,
    up: Conv,
    depth: Tensor,
    bias: Tensor,
    down: Conv,
}

fn folded(weights: &Weights, at: &str) -> Result<(Vec<f32>, Vec<f32>), String> {
    let mut depth = weights.shaped(&format!("{at}.depthwise_conv.weight"), &[MODEL, WIDTH, 1])?;
    let part = |name: &str| weights.shaped(&format!("{at}.batch_norm.{name}"), &[MODEL]);
    let (scale, shift) = (part("weight")?, part("bias")?);
    let (mean, spread) = (part("running_mean")?, part("running_var")?);
    let mut bias = vec![0.0; MODEL];
    for channel in 0..MODEL {
        let factor = scale[channel] / (spread[channel] + LEAST).sqrt();
        depth[channel * WIDTH..(channel + 1) * WIDTH]
            .iter_mut()
            .for_each(|value| *value *= factor);
        bias[channel] = shift[channel] - mean[channel] * factor;
    }
    Ok((depth, bias))
}

impl Convolution {
    fn load(machine: &Machine, weights: &Weights, at: &str) -> Result<Self, String> {
        let (depth, bias) = folded(weights, &format!("{at}.conv"))?;
        let mut spread = depth;
        spread.resize(wide(MODEL) * WIDTH, 0.0);
        Ok(Convolution {
            norm: Norm::load(machine, weights, &format!("{at}.norm_conv"))?,
            up: linear(
                machine,
                weights,
                &format!("{at}.conv.pointwise_conv1"),
                [2 * MODEL, MODEL],
            )?,
            depth: machine.raw(&spread)?,
            bias: padded(machine, &bias)?,
            down: linear(
                machine,
                weights,
                &format!("{at}.conv.pointwise_conv2"),
                [MODEL; 2],
            )?,
        })
    }

    fn run(&self, run: &Run, x: &Tensor) -> Result<Tensor, String> {
        let doubled = self.up.same(run, &self.norm.run(run, x)?, 1)?;
        let gated = run.blank(x.rows, MODEL)?;
        let values = words(&[x.rows, MODEL]);
        run.call(over("glu", x.rows, MODEL), &[&doubled, &gated], &values)?;
        let spread = run.blank(x.rows, MODEL)?;
        let values = words(&[x.rows, MODEL, WIDTH]);
        let tensors = [&gated, &self.depth, &self.bias, &spread];
        run.call(over("depthwise", x.rows, MODEL), &tensors, &values)?;
        let out = self.down.same(run, &spread, 1)?;
        ops::mix(run, (1.0, x), (1.0, &out), x.rows)
    }
}

pub struct Block {
    first: Forward,
    attention: Attention,
    convolution: Convolution,
    second: Forward,
    out: Norm,
}

impl Block {
    pub fn load(machine: &Machine, weights: &Weights, at: &str) -> Result<Self, String> {
        Ok(Block {
            first: Forward::load(machine, weights, "feed_forward1", at)?,
            attention: Attention::load(machine, weights, at)?,
            convolution: Convolution::load(machine, weights, at)?,
            second: Forward::load(machine, weights, "feed_forward2", at)?,
            out: Norm::load(machine, weights, &format!("{at}.norm_out"))?,
        })
    }

    pub fn run(&self, run: &Run, x: &Tensor, places: &Tensor) -> Result<Tensor, String> {
        let x = self.first.run(run, x)?;
        let x = self.attention.run(run, &x, places)?;
        let x = self.convolution.run(run, &x)?;
        let x = self.second.run(run, &x)?;
        self.out.run(run, &x)
    }
}
