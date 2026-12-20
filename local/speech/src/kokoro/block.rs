use super::norm::Style;
use crate::conv::{Conv, Layout, Step};
use crate::ops;
use crate::tensor::{Machine, Run, Tensor};
use crate::weights::Weights;
use std::f32::consts::FRAC_1_SQRT_2;

pub struct Block {
    styles: [Style; 2],
    convs: [Conv; 2],
    short: Option<Conv>,
    double: Option<Conv>,
}

pub fn doubled(run: &Run, rows: usize) -> Result<Tensor, String> {
    let index: Vec<u32> = (0..2 * rows as u32).map(|row| row / 2).collect();
    run.machine().index(&index)
}

impl Block {
    pub fn load(machine: &Machine, weights: &Weights, name: &str) -> Result<Self, String> {
        let conv = |part: &str, layout: Layout| {
            Conv::load(machine, weights, &format!("{name}.{part}"), layout)
        };
        let maybe =
            |part: &str, layout: Layout| match weights.has(&format!("{name}.{part}.weight_v")) {
                true => conv(part, layout).map(Some),
                false => Ok(None),
            };
        Ok(Block {
            styles: [
                Style::load(weights, &format!("{name}.norm1"), None)?,
                Style::load(weights, &format!("{name}.norm2"), None)?,
            ],
            convs: [conv("conv1", Layout::Plain)?, conv("conv2", Layout::Plain)?],
            short: maybe("conv1x1", Layout::Plain)?,
            double: maybe("pool", Layout::Each)?,
        })
    }

    pub fn run(&self, run: &Run, x: &Tensor, style: &[f32]) -> Result<Tensor, String> {
        let mut long = self.styles[0].column(run, x, style)?;
        let mut short = x.clone();
        if let Some(double) = &self.double {
            let step = Step {
                stride: 2,
                padding: 1,
                rows: 2 * x.rows,
            };
            long = double.each(run, &long, step)?;
            let index = doubled(run, x.rows)?;
            short = ops::joined(run, &[(x, &index)], 2 * x.rows)?;
        }
        let long = self.convs[0].same(run, &long, 1)?;
        let long = self.styles[1].column(run, &long, style)?;
        let long = self.convs[1].same(run, &long, 1)?;
        if let Some(conv) = &self.short {
            short = conv.same(run, &short, 1)?;
        }
        let half = FRAC_1_SQRT_2;
        ops::mix(run, (half, &long), (half, &short), long.rows)
    }
}
