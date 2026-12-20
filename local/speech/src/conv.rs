use crate::ops::{LANES, over, pad, words};
use crate::tensor::{Machine, Run, Tensor, wide};
use crate::weights::Weights;
use apple::gpu::Work;

const TILE_ROWS: usize = 32;
const TILE_COLUMNS: usize = 16;

#[derive(Clone, Copy)]
pub struct Step {
    pub stride: usize,
    pub padding: usize,
    pub rows: usize,
}

pub struct Conv {
    weight: Tensor,
    bias: Tensor,
    pub inputs: usize,
    pub outputs: usize,
    pub width: usize,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Layout {
    Plain,
    Turned,
    Each,
}

fn normalized(weights: &Weights, name: &str) -> Result<(Vec<f32>, Vec<usize>), String> {
    let plain = format!("{name}.weight");
    if weights.has(&plain) {
        let found = weights.array(&plain)?;
        return Ok((found.values, found.shape));
    }
    let mut found = weights.array(&format!("{name}.weight_v"))?;
    let sizes = weights.array(&format!("{name}.weight_g"))?.values;
    let part = found.values.len() / sizes.len().max(1);
    for (values, size) in found.values.chunks_mut(part.max(1)).zip(sizes) {
        let length = values.iter().map(|value| value * value).sum::<f32>().sqrt() + 1e-7;
        values.iter_mut().for_each(|value| *value *= size / length);
    }
    Ok((found.values, found.shape))
}

fn turned(values: &[f32], sides: (usize, usize, usize), layout: Layout) -> Vec<f32> {
    let (first, second, width) = sides;
    let (one_wide, two_wide) = (wide(first), wide(second));
    let lines = if layout == Layout::Each { 1 } else { two_wide };
    let mut turned = vec![0.0; width * one_wide * lines];
    for (at, value) in values.iter().enumerate() {
        let (one, two, tap) = (at / width / second, at / width % second, at % width);
        let row = match layout {
            Layout::Each => tap,
            _ => tap * two_wide + two,
        };
        turned[row * one_wide + one] = *value;
    }
    turned
}

impl Conv {
    pub fn load(
        machine: &Machine,
        weights: &Weights,
        name: &str,
        layout: Layout,
    ) -> Result<Self, String> {
        let (values, shape) = normalized(weights, name)?;
        let held = format!("{name}.bias");
        let bias = match weights.has(&held) {
            true => weights.array(&held)?.values,
            false => Vec::new(),
        };
        Conv::made(machine, (&values, &shape), &bias, layout)
            .map_err(|error| format!("{name}: {error}"))
    }

    pub fn made(
        machine: &Machine,
        (values, shape): (&[f32], &[usize]),
        bias: &[f32],
        layout: Layout,
    ) -> Result<Self, String> {
        let (first, second, width) = match *shape {
            [first, second] => (first, second, 1),
            [first, second, width] => (first, second, width),
            _ => return Err("this is not a layer".to_string()),
        };
        let (outputs, inputs) = match layout {
            Layout::Plain => (first, second),
            Layout::Turned => (second, first),
            Layout::Each => (first, first),
        };
        let mut held = vec![0.0; wide(outputs)];
        if !bias.is_empty() {
            if bias.len() != outputs {
                return Err(format!("{} biases for {outputs} outputs", bias.len()));
            }
            held[..outputs].copy_from_slice(bias);
        }
        let turned = turned(values, (first, second, width), layout);
        Ok(Conv {
            weight: machine.raw(&turned)?,
            bias: machine.raw(&held)?,
            inputs,
            outputs,
            width,
        })
    }

    fn takes(&self, x: &Tensor) -> Result<(), String> {
        match x.columns == self.inputs {
            true => Ok(()),
            false => Err(format!(
                "a layer of {} inputs got {}",
                self.inputs, x.columns
            )),
        }
    }

    pub fn same(&self, run: &Run, x: &Tensor, dilation: usize) -> Result<Tensor, String> {
        self.takes(x)?;
        let reach = (self.width - 1) * dilation;
        let padded = match reach {
            0 => x.clone(),
            _ => pad(
                run,
                x,
                reach / 2,
                x.rows.next_multiple_of(TILE_ROWS) + reach,
            )?,
        };
        let y = run.blank(x.rows, self.outputs)?;
        let work = Work {
            kernel: "conv",
            groups: [
                wide(self.outputs).div_ceil(TILE_COLUMNS),
                x.rows.div_ceil(TILE_ROWS),
            ],
            threads: [LANES, 1],
        };
        let values = words(&[x.rows, self.inputs, self.outputs, self.width, dilation]);
        run.call(work, &[&padded, &self.weight, &self.bias, &y], &values)?;
        Ok(y)
    }

    fn stepped(&self, run: &Run, x: &Tensor, kernel: &str, step: Step) -> Result<Tensor, String> {
        self.takes(x)?;
        let y = run.blank(step.rows, self.outputs)?;
        let values = words(&[
            step.rows,
            self.inputs,
            self.outputs,
            self.width,
            step.stride,
            step.padding,
            x.rows,
        ]);
        let work = over(kernel, step.rows, self.outputs);
        run.call(work, &[x, &self.weight, &self.bias, &y], &values)?;
        Ok(y)
    }

    pub fn strided(&self, run: &Run, x: &Tensor, step: Step) -> Result<Tensor, String> {
        self.stepped(run, x, "conv_strided", step)
    }

    pub fn spread(&self, run: &Run, x: &Tensor, step: Step) -> Result<Tensor, String> {
        self.stepped(run, x, "conv_spread", step)
    }

    pub fn each(&self, run: &Run, x: &Tensor, step: Step) -> Result<Tensor, String> {
        self.stepped(run, x, "conv_each", step)
    }
}

#[cfg(test)]
mod tests;
