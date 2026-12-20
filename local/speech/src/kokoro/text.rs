use super::norm::Norm;
use super::reader::row;
use super::recurrent::Recurrent;
use crate::conv::{Conv, Layout};
use crate::ops;
use crate::tensor::{Machine, Run, Tensor};
use crate::weights::{Array, Weights};

const LAYERS: usize = 3;
const COLUMNS: usize = 512;

pub struct Text {
    table: Array,
    layers: Vec<(Conv, Norm)>,
    recurrent: Recurrent,
}

impl Text {
    pub fn load(machine: &Machine, weights: &Weights) -> Result<Self, String> {
        let layers = (0..LAYERS).map(|at| {
            let conv = format!("text_encoder.cnn.{at}.0");
            let norm = ["gamma", "beta"].map(|part| format!("text_encoder.cnn.{at}.1.{part}"));
            Ok((
                Conv::load(machine, weights, &conv, Layout::Plain)?,
                Norm::load(machine, weights, [&norm[0], &norm[1]], 1e-5)?,
            ))
        });
        Ok(Text {
            table: weights.array("text_encoder.embedding.weight")?,
            layers: layers.collect::<Result<_, String>>()?,
            recurrent: Recurrent::load(machine, weights, "text_encoder.lstm")?,
        })
    }

    pub fn run(&self, run: &Run, ids: &[u32]) -> Result<Tensor, String> {
        let mut all = Vec::with_capacity(ids.len() * COLUMNS);
        for id in ids {
            all.extend_from_slice(row(&self.table, *id as usize, COLUMNS)?);
        }
        let mut x = run.machine().tensor(&all, ids.len(), COLUMNS)?;
        for (conv, norm) in &self.layers {
            x = norm.run(run, &conv.same(run, &x, 1)?)?;
            x = ops::leaky(run, &x, 0.2)?;
        }
        self.recurrent.run(run, &x)
    }
}
