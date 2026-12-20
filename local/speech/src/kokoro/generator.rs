use super::norm::Style;
use super::pulse::Pulse;
use crate::conv::{Conv, Layout, Step};
use crate::ops;
use crate::tensor::{Machine, Run, Tensor};
use crate::weights::Weights;

const DILATIONS: [usize; 3] = [1, 3, 5];
const KERNELS: usize = 3;

struct Ring {
    layers: Vec<(Style, Conv, Style, Conv, usize)>,
}

struct Stage {
    up: Conv,
    rate: usize,
    entry: Conv,
    step: usize,
    hiss: Ring,
    rings: Vec<Ring>,
}

pub struct Generator {
    pulse: Pulse,
    stages: Vec<Stage>,
    out: Conv,
}

impl Ring {
    fn load(machine: &Machine, weights: &Weights, name: &str) -> Result<Self, String> {
        let layers = DILATIONS.iter().enumerate().map(|(at, dilation)| {
            let style = |part: usize| {
                let alpha = format!("{name}.alpha{part}.{at}");
                Style::load(weights, &format!("{name}.adain{part}.{at}"), Some(&alpha))
            };
            let conv = |part: usize| {
                let conv = format!("{name}.convs{part}.{at}");
                Conv::load(machine, weights, &conv, Layout::Plain)
            };
            Ok((style(1)?, conv(1)?, style(2)?, conv(2)?, *dilation))
        });
        Ok(Ring {
            layers: layers.collect::<Result<_, String>>()?,
        })
    }

    fn run(&self, run: &Run, x: &Tensor, style: &[f32]) -> Result<Tensor, String> {
        let mut x = x.clone();
        for (first, wide, second, plain, dilation) in &self.layers {
            let found = first.column(run, &x, style)?;
            let found = wide.same(run, &found, *dilation)?;
            let found = second.column(run, &found, style)?;
            let found = plain.same(run, &found, 1)?;
            x = ops::mix(run, (1.0, &found), (1.0, &x), x.rows)?;
        }
        Ok(x)
    }
}

impl Stage {
    fn load(machine: &Machine, weights: &Weights, at: usize) -> Result<Self, String> {
        let name = |part: &str, at: usize| format!("decoder.generator.{part}.{at}");
        let rings = (0..KERNELS)
            .map(|ring| Ring::load(machine, weights, &name("resblocks", at * KERNELS + ring)));
        Ok(Stage {
            up: Conv::load(machine, weights, &name("ups", at), Layout::Turned)?,
            rate: [10, 6][at],
            entry: Conv::load(machine, weights, &name("noise_convs", at), Layout::Plain)?,
            step: [6, 1][at],
            hiss: Ring::load(machine, weights, &name("noise_res", at))?,
            rings: rings.collect::<Result<_, _>>()?,
        })
    }

    fn run(&self, run: &Run, x: &Tensor, around: (&Tensor, &[f32])) -> Result<Tensor, String> {
        let (spectrum, style) = around;
        let x = ops::leaky(run, x, 0.1)?;
        let rows = x.rows * self.rate;
        let step = Step {
            stride: self.rate,
            padding: (self.up.width - self.rate) / 2,
            rows,
        };
        let mut x = self.up.spread(run, &x, step)?;
        let hiss = match self.step {
            1 => {
                x = ops::pad(run, &x, 1, rows + 1)?;
                self.entry.same(run, spectrum, 1)?
            }
            stride => {
                let step = Step {
                    stride,
                    padding: stride.div_ceil(2),
                    rows,
                };
                self.entry.strided(run, spectrum, step)?
            }
        };
        let hiss = self.hiss.run(run, &hiss, style)?;
        let x = ops::mix(run, (1.0, &x), (1.0, &hiss), x.rows)?;
        let mut sum: Option<Tensor> = None;
        let share = 1.0 / KERNELS as f32;
        for ring in &self.rings {
            let found = ring.run(run, &x, style)?;
            sum = Some(match sum {
                Some(sum) => ops::mix(run, (1.0, &sum), (share, &found), x.rows)?,
                None => ops::mix(run, (share, &found), (0.0, &x), x.rows)?,
            });
        }
        sum.ok_or_else(|| "the voice has no rings".to_string())
    }
}

impl Generator {
    pub fn load(machine: &Machine, weights: &Weights) -> Result<Self, String> {
        let out = "decoder.generator.conv_post";
        Ok(Generator {
            pulse: Pulse::load(machine, weights)?,
            stages: vec![
                Stage::load(machine, weights, 0)?,
                Stage::load(machine, weights, 1)?,
            ],
            out: Conv::load(machine, weights, out, Layout::Plain)?,
        })
    }

    pub fn run(
        &self,
        run: &Run,
        x: &Tensor,
        style: &[f32],
        pitch: &[f32],
        noise: Option<u32>,
    ) -> Result<Tensor, String> {
        let spectrum = self.pulse.spectrum(run, pitch, noise)?;
        let mut x = x.clone();
        for stage in &self.stages {
            x = stage.run(run, &x, (&spectrum, style))?;
        }
        let x = ops::leaky(run, &x, 0.01)?;
        self.pulse
            .sound(run, &self.out.same(run, &x, 1)?, pitch.len())
    }
}
