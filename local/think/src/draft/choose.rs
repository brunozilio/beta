use super::file::Tensors;
use super::pack::widen;
use super::{Draft, RANK, ROWS};

const NARROW: u32 = 95_744;
const SUBSET: u32 = 148_288;
const SPECIAL: u32 = 248_000;
const WINDOW: usize = 64;
const CANDIDATES: usize = 16;
const STOPS: [u32; 2] = [248_044, 248_046];
const SLOPE: f32 = 0.7;
const INTERCEPTS: [f32; 7] = [0.0, -0.35, -0.8, -0.75, -0.75, -0.85, -0.45];

pub fn estimate(scores: &[f32], chosen: f32, position: usize) -> f32 {
    let high = scores.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    let total: f32 = scores.iter().map(|score| (score - high).exp()).sum();
    let q = ((chosen - high).exp() / total).clamp(1e-6, 1.0 - 1e-6);
    let logit = (q / (1.0 - q)).ln();
    let lift = INTERCEPTS.get(position).copied().unwrap_or(-0.85);
    1.0 / (1.0 + (-(SLOPE * logit + lift)).exp())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Vocabulary {
    Narrow,
    Subset,
    Whole,
}

impl Vocabulary {
    pub fn rows(self, whole: usize) -> usize {
        match self {
            Vocabulary::Narrow => NARROW as usize,
            Vocabulary::Subset => SUBSET as usize,
            Vocabulary::Whole => whole,
        }
    }
}

pub fn vocabulary(tokens: &[u32], anchor: u32) -> Vocabulary {
    let recent = &tokens[tokens.len().saturating_sub(WINDOW - 1)..];
    let within = |edge: u32| {
        std::iter::once(&anchor)
            .chain(recent)
            .all(|token| *token < edge || *token >= SPECIAL)
    };
    match (within(NARROW), within(SUBSET)) {
        (true, _) => Vocabulary::Narrow,
        (false, true) => Vocabulary::Subset,
        _ => Vocabulary::Whole,
    }
}

pub fn top(row: &[f32]) -> Vec<(f32, u32)> {
    let mut best: Vec<(f32, u32)> = Vec::with_capacity(CANDIDATES + 1);
    for (index, value) in row.iter().enumerate() {
        let full = best.len() == CANDIDATES;
        if full && best.last().is_some_and(|last| *value <= last.0) {
            continue;
        }
        let at = best.partition_point(|each| each.0 >= *value);
        best.insert(at, (*value, index as u32));
        best.truncate(CANDIDATES);
    }
    best
}

fn code(tensors: &Tensors, name: &str, token: u32) -> Result<Vec<f32>, String> {
    let mut bytes = vec![0; RANK * 2];
    tensors.row(name, token as usize, &mut bytes)?;
    Ok(widen(&bytes))
}

pub fn edge(before: &[f32], picked: &[f32], after: &[f32]) -> f32 {
    let mut lanes = [0.0f32; 32];
    for (index, lane) in lanes.iter_mut().enumerate() {
        for step in 0..RANK / 32 {
            let d = index + 32 * step;
            if let (Some(a), Some(b), Some(c)) = (before.get(d), picked.get(d), after.get(d)) {
                *lane += a * b * c;
            }
        }
    }
    lanes.iter().sum()
}

impl Draft {
    pub fn choose(
        &self,
        logits: &[f32],
        picked: &[f32],
        anchor: u32,
        aim: (usize, f32),
    ) -> Result<Vec<u32>, String> {
        let (most, floor) = aim;
        let mut reach = 1.0;
        let width = logits.len() / (ROWS - 1);
        let mut chain = Vec::new();
        let mut before = code(
            &self.tensors,
            "candidate_selector.predecessor_codebook",
            anchor,
        )?;
        for position in 0..(ROWS - 1).min(most) {
            let row = &logits[position * width..(position + 1) * width];
            let hidden = &picked[position * RANK..(position + 1) * RANK];
            let mut best: Option<(f32, u32)> = None;
            let mut scores = Vec::with_capacity(16);
            for (value, token) in top(row) {
                let after = code(
                    &self.tensors,
                    "candidate_selector.successor_codebook",
                    token,
                )?;
                let score = value + edge(&before, hidden, &after);
                scores.push(score);
                if best.is_none_or(|(high, _)| score > high) {
                    best = Some((score, token));
                }
            }
            let Some((chosen, token)) = best else { break };
            reach *= estimate(&scores, chosen, position);
            if STOPS.contains(&token) || reach < floor {
                break;
            }
            chain.push(token);
            before = code(
                &self.tensors,
                "candidate_selector.predecessor_codebook",
                token,
            )?;
        }
        Ok(chain)
    }
}
