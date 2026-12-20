use crate::model::Model;

pub const STOPS: [u32; 2] = [248_044, 248_046];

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
    pub fn reply(
        &mut self,
        prompt: &[u32],
        limit: usize,
        sampling: Sampling,
        each: &mut dyn FnMut(u32) -> bool,
    ) -> Result<Finish, String> {
        let known = self.tokens();
        let cached = match prompt.len() > known.len() && prompt.starts_with(known) {
            true => known.len(),
            false => 0,
        };
        if cached == 0 {
            self.forget();
        }
        let mut logits = self.feed(&prompt[cached..], 1)?;
        let mut state = sampling.seed.max(1);
        let mut finish = Finish {
            prompt: prompt.len(),
            cached,
            produced: 0,
            ending: Ending::Length,
        };
        while finish.produced < limit {
            let token = pick(&logits, &sampling, &mut state);
            if STOPS.contains(&token) {
                finish.ending = Ending::Stop;
                break;
            }
            finish.produced += 1;
            if !each(token) {
                finish.ending = Ending::Halted;
                break;
            }
            logits = self.feed(&[token], 1)?;
        }
        Ok(finish)
    }
}

#[cfg(test)]
mod tests;
