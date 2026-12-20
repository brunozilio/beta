use super::block::Block;
use super::generator::Generator;
use crate::conv::{Conv, Layout, Step};
use crate::ops;
use crate::tensor::{Machine, Run, Tensor};
use crate::weights::Weights;

const BLOCKS: usize = 4;

pub struct Decoder {
    pitch: Conv,
    energy: Conv,
    entry: Block,
    side: Conv,
    blocks: Vec<Block>,
    generator: Generator,
}

pub struct Spoken<'a> {
    pub text: &'a Tensor,
    pub pitch: &'a Tensor,
    pub energy: &'a Tensor,
    pub style: &'a [f32],
}

impl Decoder {
    pub fn load(machine: &Machine, weights: &Weights) -> Result<Self, String> {
        let conv =
            |name: &str| Conv::load(machine, weights, &format!("decoder.{name}"), Layout::Plain);
        let block = |name: &str| Block::load(machine, weights, &format!("decoder.{name}"));
        let blocks = (0..BLOCKS).map(|at| block(&format!("decode.{at}")));
        Ok(Decoder {
            pitch: conv("F0_conv")?,
            energy: conv("N_conv")?,
            entry: block("encode")?,
            side: conv("asr_res.0")?,
            blocks: blocks.collect::<Result<_, _>>()?,
            generator: Generator::load(machine, weights)?,
        })
    }

    pub fn body(&self, run: &Run, spoken: &Spoken) -> Result<Tensor, String> {
        let rows = spoken.text.rows;
        let step = Step {
            stride: 2,
            padding: 1,
            rows,
        };
        let pitch = self.pitch.strided(run, spoken.pitch, step)?;
        let energy = self.energy.strided(run, spoken.energy, step)?;
        let all = run.machine().index(&(0..rows as u32).collect::<Vec<_>>())?;
        let parts = [(spoken.text, &all), (&pitch, &all), (&energy, &all)];
        let mut x = self
            .entry
            .run(run, &ops::joined(run, &parts, rows)?, spoken.style)?;
        let side = self.side.same(run, spoken.text, 1)?;
        for block in &self.blocks {
            let parts = [(&x, &all), (&side, &all), (&pitch, &all), (&energy, &all)];
            let joined = ops::joined(run, &parts, rows)?;
            x = block.run(run, &joined, spoken.style)?;
        }
        Ok(x)
    }

    pub fn sound(
        &self,
        run: &Run,
        x: &Tensor,
        style: &[f32],
        pitch: &[f32],
        noise: Option<u32>,
    ) -> Result<Tensor, String> {
        self.generator.run(run, x, style, pitch, noise)
    }
}
