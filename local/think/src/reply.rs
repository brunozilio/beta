mod step;

use crate::model::Model;
use step::{Pace, Run};

pub const STOPS: [u32; 2] = [248_044, 248_046];
const START: u32 = 248_045;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sampling {
    pub temperature: f32,
    pub top_k: usize,
    pub top_p: f32,
    pub seed: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ending {
    Stop,
    Length,
    Halted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Finish {
    pub prompt: usize,
    pub cached: usize,
    pub produced: usize,
    pub ending: Ending,
}

fn best(logits: &[f32]) -> u32 {
    let mut found = 0;
    for (index, value) in logits.iter().enumerate() {
        if *value > logits.get(found).copied().unwrap_or(f32::NEG_INFINITY) {
            found = index;
        }
    }
    found as u32
}

fn next_random(state: &mut u64) -> f32 {
    *state ^= *state << 13;
    *state ^= *state >> 7;
    *state ^= *state << 17;
    (*state >> 40) as f32 / (1u64 << 24) as f32
}

pub fn pick(logits: &[f32], sampling: &Sampling, state: &mut u64) -> u32 {
    if sampling.temperature <= 0.0 || sampling.top_k == 1 {
        return best(logits);
    }
    let keep = sampling.top_k.clamp(1, logits.len().max(1));
    let mut ranked: Vec<(f32, u32)> = logits
        .iter()
        .enumerate()
        .map(|(index, value)| (*value, index as u32))
        .collect();
    let order = |a: &(f32, u32), b: &(f32, u32)| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1));
    if keep < ranked.len() {
        ranked.select_nth_unstable_by(keep - 1, order);
        ranked.truncate(keep);
    }
    ranked.sort_by(order);
    let top = ranked.first().map_or(0.0, |first| first.0);
    let weights: Vec<f32> = ranked
        .iter()
        .map(|(value, _)| ((value - top) / sampling.temperature).exp())
        .collect();
    let total: f32 = weights.iter().sum();
    let mut kept = 0.0;
    let mut cut = weights.len();
    for (index, weight) in weights.iter().enumerate() {
        kept += weight / total;
        if kept >= sampling.top_p {
            cut = index + 1;
            break;
        }
    }
    let mass: f32 = weights.iter().take(cut).sum();
    let mut aim = next_random(state) * mass;
    for (index, weight) in weights.iter().take(cut).enumerate() {
        aim -= weight;
        if aim <= 0.0 {
            return ranked.get(index).map_or(0, |pair| pair.1);
        }
    }
    ranked.first().map_or(0, |pair| pair.1)
}

impl Model {
    fn resume(&mut self, prompt: &[u32]) -> usize {
        let known = self.tokens.len();
        if prompt.len() > known && prompt.starts_with(&self.tokens) {
            return known;
        }
        let saved = self.saved.take();
        let usable = saved
            .as_ref()
            .filter(|mark| prompt.len() > mark.tokens().len() && prompt.starts_with(mark.tokens()));
        let cached = match usable {
            Some(mark) => {
                self.rewind(mark);
                mark.tokens().len()
            }
            None => {
                self.forget();
                0
            }
        };
        self.saved = saved;
        cached
    }

    pub fn reply(
        &mut self,
        prompt: &[u32],
        limit: usize,
        sampling: Sampling,
        each: &mut dyn FnMut(u32) -> bool,
    ) -> Result<Finish, String> {
        let cached = self.resume(prompt);
        let boundary = prompt.iter().rposition(|token| *token == START);
        let fed = match boundary {
            Some(at) if at > cached => {
                self.feed(&prompt[cached..at], 0)?;
                self.saved = Some(self.mark()?);
                at
            }
            _ => cached,
        };
        let logits = self.feed(&prompt[fed..], 1)?;
        let mut state = sampling.seed.max(1);
        let mut finish = Finish {
            prompt: prompt.len(),
            cached,
            produced: 0,
            ending: Ending::Length,
        };
        let mut token = pick(&logits, &sampling, &mut state);
        let mut run = Run {
            limit,
            sampling,
            state: &mut state,
            each,
            pace: Pace::default(),
        };
        while let Some(next) = self.step(token, &mut run, &mut finish)? {
            token = next;
        }
        Ok(finish)
    }
}

#[cfg(test)]
mod tests;
