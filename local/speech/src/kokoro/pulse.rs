use super::RATE;
use crate::ops::{LANES, over};
use crate::tensor::{Machine, Run, Tensor};
use crate::weights::Weights;
use apple::gpu::Work;

const HARMONICS: usize = 9;
const FRAME: usize = 300;
const HOP: usize = 5;
const BINS: usize = 11;

pub struct Pulse {
    merge: Tensor,
}

fn each(kernel: &str, count: usize) -> Work<'_> {
    Work {
        kernel,
        groups: [count.div_ceil(LANES * 8), 1],
        threads: [LANES * 8, 1],
    }
}

pub fn phases(pitch: &[f32]) -> Vec<f32> {
    let mut sums = [0.0f64; HARMONICS];
    let mut all = Vec::with_capacity(pitch.len() * HARMONICS * 2);
    for pitch in pitch {
        for (harmonic, sum) in sums.iter_mut().enumerate() {
            let turn = f64::from(*pitch) * (harmonic + 1) as f64 / f64::from(RATE);
            let step = turn.rem_euclid(1.0) * FRAME as f64;
            *sum = (*sum + step).rem_euclid(1.0);
            all.extend([*sum as f32, step as f32]);
        }
    }
    all
}

impl Pulse {
    pub fn load(machine: &Machine, weights: &Weights) -> Result<Self, String> {
        let name = "decoder.generator.m_source.l_linear";
        let mut merge = weights.shaped(&format!("{name}.weight"), &[1, HARMONICS])?;
        merge.extend(weights.shaped(&format!("{name}.bias"), &[1])?);
        Ok(Pulse {
            merge: machine.raw(&merge)?,
        })
    }

    pub fn spectrum(&self, run: &Run, pitch: &[f32], noise: Option<u32>) -> Result<Tensor, String> {
        let samples = pitch.len() * FRAME;
        let held = run.machine().raw(pitch)?;
        let phase = run.machine().raw(&phases(pitch))?;
        let wave = run.blank(1, samples)?;
        let loud = if noise.is_some() { 1.0f32 } else { 0.0 };
        let values = [pitch.len() as u32, noise.unwrap_or(0), loud.to_bits()];
        let buffers = [&held, &phase, &self.merge, &wave];
        run.call(each("excite", samples), &buffers, &values)?;
        let frames = samples / HOP + 1;
        let y = run.blank(frames, 2 * BINS)?;
        let values = [samples as u32, frames as u32];
        run.call(over("analyze", frames, 2 * BINS), &[&wave, &y], &values)?;
        Ok(y)
    }

    pub fn sound(&self, run: &Run, x: &Tensor, frames: usize) -> Result<Tensor, String> {
        let samples = frames * FRAME;
        let y = run.blank(1, samples)?;
        let values = [samples as u32, x.rows as u32];
        run.call(each("synthesize", samples), &[x, &y], &values)?;
        Ok(y)
    }
}
