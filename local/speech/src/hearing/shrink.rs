use std::f32::consts::PI;

const REACH: usize = 16;
const CUTOFF: f32 = 0.3;

pub struct Shrink {
    kept: Vec<f32>,
    first: usize,
    next: usize,
    phases: [Vec<f32>; 2],
}

fn tap(distance: f32) -> f32 {
    let wave = match distance == 0.0 {
        true => 2.0 * CUTOFF,
        false => (2.0 * PI * CUTOFF * distance).sin() / (PI * distance),
    };
    let edge = distance / REACH as f32;
    let window = match edge.abs() < 1.0 {
        true => 0.5 + 0.5 * (PI * edge).cos(),
        false => 0.0,
    };
    wave * window
}

fn phase(half: bool) -> Vec<f32> {
    let offset = if half { 0.5 } else { 0.0 };
    (0..2 * REACH)
        .map(|at| tap(offset - (at as f32 - REACH as f32 + 1.0)))
        .collect()
}

impl Default for Shrink {
    fn default() -> Self {
        Shrink {
            kept: Vec::new(),
            first: 0,
            next: 0,
            phases: [phase(false), phase(true)],
        }
    }
}

impl Shrink {
    pub fn push(&mut self, samples: &[f32]) -> Vec<f32> {
        self.kept.extend_from_slice(samples);
        let end = self.first + self.kept.len();
        let mut out = Vec::new();
        loop {
            let (whole, half) = (3 * self.next / 2, (3 * self.next) % 2 == 1);
            if whole + REACH >= end {
                break;
            }
            let taps = &self.phases[usize::from(half)];
            let mut sum = 0.0;
            for (at, weight) in taps.iter().enumerate() {
                let place = (whole + at + 1).checked_sub(REACH);
                if let Some(index) = place.and_then(|place| place.checked_sub(self.first)) {
                    sum += self.kept[index] * weight;
                }
            }
            out.push(sum);
            self.next += 1;
        }
        let oldest = (3 * self.next / 2).saturating_sub(REACH);
        if oldest > self.first {
            self.kept.drain(..oldest - self.first);
            self.first = oldest;
        }
        out
    }
}

#[cfg(test)]
mod tests;
