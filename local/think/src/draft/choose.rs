use super::file::Tensors;
use super::pack::widen;
use super::{Draft, RANK, ROWS};
use crate::top::Ranked;

const NARROW: u32 = 95_744;
const SUBSET: u32 = 148_288;
const SPECIAL: u32 = 248_000;
const WINDOW: usize = 64;
const CANDIDATES: usize = 16;
const GUESSES: usize = 15;
const BASE: f32 = 12.0;
const ROW: f32 = 1.0;
const RATE: f32 = 0.7;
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

pub struct Guess {
    pub token: u32,
    pub parent: Option<usize>,
}

struct Open {
    value: f32,
    token: u32,
    parent: Option<usize>,
    depth: usize,
}

fn graft(guesses: &mut Vec<Guess>, chain: &[u32], mut gain: f32) {
    let mut parent = None;
    let mut value = 1.0;
    for token in chain {
        value *= RATE;
        let known = guesses
            .iter()
            .position(|guess| guess.parent == parent && guess.token == *token);
        if let Some(index) = known {
            parent = Some(index);
            continue;
        }
        let spent = BASE + ROW * guesses.len() as f32;
        if guesses.len() >= GUESSES || value * spent <= ROW * gain {
            return;
        }
        gain += value;
        guesses.push(Guess {
            token: *token,
            parent,
        });
        parent = Some(guesses.len() - 1);
    }
}

impl Draft {
    fn expand(
        &self,
        ranked: &[Ranked],
        picked: &[f32],
        from: (u32, Option<usize>),
        at: (usize, f32),
    ) -> Result<Vec<Open>, String> {
        let (token, parent) = from;
        let (depth, value) = at;
        let (Some(row), Some(hidden)) = (
            ranked.get(depth),
            picked.get(depth * RANK..(depth + 1) * RANK),
        ) else {
            return Ok(Vec::new());
        };
        let before = code(
            &self.tensors,
            "candidate_selector.predecessor_codebook",
            token,
        )?;
        let mut scored = Vec::with_capacity(CANDIDATES);
        for &(logit, token) in row.iter().take(CANDIDATES) {
            let after = code(
                &self.tensors,
                "candidate_selector.successor_codebook",
                token,
            )?;
            scored.push((logit + edge(&before, hidden, &after), token));
        }
        let scores: Vec<f32> = scored.iter().map(|pair| pair.0).collect();
        Ok(scored
            .iter()
            .filter(|(_, token)| !STOPS.contains(token))
            .map(|&(score, token)| Open {
                value: value * estimate(&scores, score, depth),
                token,
                parent,
                depth,
            })
            .collect())
    }

    pub fn choose(
        &self,
        ranked: &[Ranked],
        picked: &[f32],
        anchor: u32,
        aim: (usize, &[u32]),
    ) -> Result<Vec<Guess>, String> {
        let (most, chain) = aim;
        let deepest = (ROWS - 1).min(most);
        let mut open = match deepest {
            0 => Vec::new(),
            _ => self.expand(ranked, picked, (anchor, None), (0, 1.0))?,
        };
        let mut guesses: Vec<Guess> = Vec::new();
        let mut gain = 1.0;
        while guesses.len() < GUESSES {
            let best =
                open.iter()
                    .enumerate()
                    .fold(
                        None,
                        |best: Option<(usize, f32)>, (index, each)| match best {
                            Some((_, value)) if value >= each.value => best,
                            _ => Some((index, each.value)),
                        },
                    );
            let Some((index, value)) = best else { break };
            let spent = BASE + ROW * guesses.len() as f32;
            if value * spent <= ROW * gain {
                break;
            }
            let chosen = open.remove(index);
            gain += value;
            guesses.push(Guess {
                token: chosen.token,
                parent: chosen.parent,
            });
            if chosen.depth + 1 < deepest {
                let from = (chosen.token, Some(guesses.len() - 1));
                open.extend(self.expand(ranked, picked, from, (chosen.depth + 1, value))?);
            }
        }
        graft(&mut guesses, &chain[..chain.len().min(deepest)], gain);
        Ok(guesses)
    }
}
