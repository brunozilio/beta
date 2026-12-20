use crate::ops;
use crate::tensor::{Machine, Run, Tensor, wide};
use crate::weights::Weights;

pub struct Norm {
    weight: Tensor,
    bias: Tensor,
    least: f32,
}

pub struct Style {
    weight: Vec<f32>,
    bias: Vec<f32>,
    alpha: Vec<f32>,
    inputs: usize,
}

impl Norm {
    pub fn load(
        machine: &Machine,
        weights: &Weights,
        names: [&str; 2],
        least: f32,
    ) -> Result<Self, String> {
        Ok(Norm {
            weight: machine.raw(&weights.array(names[0])?.values)?,
            bias: machine.raw(&weights.array(names[1])?.values)?,
            least,
        })
    }

    pub fn run(&self, run: &Run, x: &Tensor) -> Result<Tensor, String> {
        ops::layer_norm(run, x, (&self.weight, &self.bias), self.least)
    }
}

impl Style {
    pub fn load(weights: &Weights, name: &str, alpha: Option<&str>) -> Result<Self, String> {
        let weight = weights.array(&format!("{name}.fc.weight"))?;
        let bias = weights.array(&format!("{name}.fc.bias"))?.values;
        let alpha = match alpha {
            Some(alpha) => weights.array(alpha)?.values,
            None => Vec::new(),
        };
        let whole = weight.shape.first() == Some(&bias.len());
        let matched = alpha.is_empty() || alpha.len() * 2 == bias.len();
        match (weight.shape.get(1), whole && matched) {
            (Some(inputs), true) if *inputs > 0 => Ok(Style {
                inputs: *inputs,
                weight: weight.values,
                bias,
                alpha,
            }),
            _ => Err(format!("{name} is not a style layer")),
        }
    }

    fn drawn(&self, style: &[f32]) -> Vec<f32> {
        let rows = self.weight.chunks(self.inputs).zip(&self.bias);
        rows.map(|(row, bias)| row.iter().zip(style).map(|(a, b)| a * b).sum::<f32>() + bias)
            .collect()
    }

    pub fn column(&self, run: &Run, x: &Tensor, style: &[f32]) -> Result<Tensor, String> {
        let drawn = self.drawn(style);
        let (stride, half) = (wide(x.columns), drawn.len() / 2);
        if half != x.columns {
            return Err(format!("a style of {half} met {} columns", x.columns));
        }
        let mut all = vec![0.0; 3 * stride];
        all[..half].copy_from_slice(&drawn[..half]);
        all[stride..stride + half].copy_from_slice(&drawn[half..]);
        all[2 * stride..2 * stride + self.alpha.len()].copy_from_slice(&self.alpha);
        let held = run.machine().raw(&all)?;
        ops::styled(run, x, &held, !self.alpha.is_empty())
    }

    pub fn row(&self, run: &Run, x: &Tensor, style: &[f32]) -> Result<Tensor, String> {
        let drawn = self.drawn(style);
        let half = drawn.len() / 2;
        let scale: Vec<f32> = drawn[..half].iter().map(|value| value + 1.0).collect();
        let scale = run.machine().raw(&scale)?;
        let shift = run.machine().raw(&drawn[half..])?;
        ops::layer_norm(run, x, (&scale, &shift), 1e-5)
    }
}
