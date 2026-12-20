use crate::conv::{Conv, Layout};
use crate::ops;
use crate::tensor::{Machine, Run, Tensor};
use crate::weights::Weights;

const CELLS: usize = 256;
const GATES: usize = 4 * CELLS;

struct Way {
    entry: Conv,
    memory: Tensor,
}

pub struct Recurrent {
    ways: [Way; 2],
}

impl Way {
    fn load(
        machine: &Machine,
        weights: &Weights,
        name: &str,
        suffix: &str,
    ) -> Result<Self, String> {
        let entry = weights.array(&format!("{name}.weight_ih_l0{suffix}"))?;
        let first = weights.shaped(&format!("{name}.bias_ih_l0{suffix}"), &[GATES])?;
        let second = weights.shaped(&format!("{name}.bias_hh_l0{suffix}"), &[GATES])?;
        let bias: Vec<f32> = first.iter().zip(&second).map(|(a, b)| a + b).collect();
        let memory = weights.shaped(&format!("{name}.weight_hh_l0{suffix}"), &[GATES, CELLS])?;
        let shape = (&entry.values[..], &entry.shape[..]);
        Ok(Way {
            entry: Conv::made(machine, shape, &bias, Layout::Plain)?,
            memory: machine.raw(&memory)?,
        })
    }
}

impl Recurrent {
    pub fn load(machine: &Machine, weights: &Weights, name: &str) -> Result<Self, String> {
        Ok(Recurrent {
            ways: [
                Way::load(machine, weights, name, "")?,
                Way::load(machine, weights, name, "_reverse")?,
            ],
        })
    }

    pub fn run(&self, run: &Run, x: &Tensor) -> Result<Tensor, String> {
        let [ahead, back] = &self.ways;
        let entries = [ahead.entry.same(run, x, 1)?, back.entry.same(run, x, 1)?];
        ops::recurrent(
            run,
            [(&entries[0], &ahead.memory), (&entries[1], &back.memory)],
        )
    }
}
