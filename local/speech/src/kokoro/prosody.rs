use super::block::Block;
use super::norm::Style;
use super::recurrent::Recurrent;
use crate::conv::{Conv, Layout};
use crate::ops;
use crate::tensor::{Machine, Run, Tensor};
use crate::weights::Weights;

const LAYERS: usize = 3;
const LONGEST: f32 = 100.0;

pub struct Prosody {
    layers: Vec<(Recurrent, Style)>,
    timing: Recurrent,
    lengths: Conv,
    shared: Recurrent,
    pitch: Curve,
    energy: Curve,
}

struct Curve {
    blocks: Vec<Block>,
    out: Conv,
}

impl Curve {
    fn load(machine: &Machine, weights: &Weights, name: &str) -> Result<Self, String> {
        let blocks = (0..3).map(|at| Block::load(machine, weights, &format!("{name}.{at}")));
        Ok(Curve {
            blocks: blocks.collect::<Result<_, _>>()?,
            out: Conv::load(machine, weights, &format!("{name}_proj"), Layout::Plain)?,
        })
    }

    fn run(&self, run: &Run, x: &Tensor, style: &[f32]) -> Result<Tensor, String> {
        let mut x = x.clone();
        for block in &self.blocks {
            x = block.run(run, &x, style)?;
        }
        self.out.same(run, &x, 1)
    }
}

impl Prosody {
    pub fn load(machine: &Machine, weights: &Weights) -> Result<Self, String> {
        let layers = (0..LAYERS).map(|at| {
            let name = |part: usize| format!("predictor.text_encoder.lstms.{part}");
            let recurrent = Recurrent::load(machine, weights, &name(2 * at))?;
            Ok((recurrent, Style::load(weights, &name(2 * at + 1), None)?))
        });
        let lengths = "predictor.duration_proj.linear_layer";
        Ok(Prosody {
            layers: layers.collect::<Result<_, String>>()?,
            timing: Recurrent::load(machine, weights, "predictor.lstm")?,
            lengths: Conv::load(machine, weights, lengths, Layout::Plain)?,
            shared: Recurrent::load(machine, weights, "predictor.shared")?,
            pitch: Curve::load(machine, weights, "predictor.F0")?,
            energy: Curve::load(machine, weights, "predictor.N")?,
        })
    }

    pub fn timed(
        &self,
        run: &Run,
        read: &Tensor,
        style: &[f32],
    ) -> Result<(Tensor, Tensor), String> {
        let machine = run.machine();
        let held = machine.tensor(style, 1, style.len())?;
        let each = machine.index(&(0..read.rows as u32).collect::<Vec<_>>())?;
        let first = machine.index(&vec![0; read.rows])?;
        let with = |x: &Tensor| ops::joined(run, &[(x, &each), (&held, &first)], read.rows);
        let mut x = with(read)?;
        for (recurrent, norm) in &self.layers {
            let found = recurrent.run(run, &x)?;
            x = with(&norm.row(run, &found, style)?)?;
        }
        let timing = self.timing.run(run, &x)?;
        Ok((x, self.lengths.same(run, &timing, 1)?))
    }

    pub fn curves(&self, run: &Run, x: &Tensor, style: &[f32]) -> Result<(Tensor, Tensor), String> {
        let shared = self.shared.run(run, x)?;
        Ok((
            self.pitch.run(run, &shared, style)?,
            self.energy.run(run, &shared, style)?,
        ))
    }
}

pub fn frames(lengths: &Tensor, speed: f32) -> Result<Vec<u32>, String> {
    let values = lengths.read()?;
    let rows = values.chunks(lengths.columns.max(1));
    Ok(rows
        .map(|row| {
            let sum: f32 = row.iter().map(|value| 1.0 / (1.0 + (-value).exp())).sum();
            let frames = (sum / speed).round_ties_even();
            if frames.is_nan() {
                1
            } else {
                frames.clamp(1.0, LONGEST) as u32
            }
        })
        .collect())
}
