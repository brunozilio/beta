use super::{Ending, Finish, STOPS, Sampling, pick};
use crate::draft::ROWS;
use crate::model::{Model, VOCABULARY};
use std::time::Instant;

const PROBE: usize = 24;
const BURST: usize = 4;
const KEEP: f64 = 0.8;

#[derive(Default)]
pub struct Pace {
    quick: [f64; 2],
    plain: [f64; 2],
    since: usize,
    burst: usize,
    probing: bool,
}

fn rate(sums: [f64; 2]) -> Option<f64> {
    (sums[1] > 0.0).then(|| sums[0] / sums[1])
}

impl Pace {
    fn wants_draft(&mut self) -> bool {
        if self.burst > 0 {
            self.burst -= 1;
            return self.probing;
        }
        self.since += 1;
        let best = match (rate(self.quick), rate(self.plain)) {
            (Some(quick), Some(plain)) => quick <= plain,
            (None, _) => true,
            (Some(_), None) => false,
        };
        if self.since < PROBE {
            return best;
        }
        self.since = 0;
        self.probing = !best;
        self.burst = BURST - 1;
        match self.probing {
            true => self.quick = [0.0; 2],
            false => self.plain = [0.0; 2],
        }
        self.probing
    }

    fn learn(&mut self, drafted: bool, seconds: f64, tokens: usize) {
        let sums = if drafted {
            &mut self.quick
        } else {
            &mut self.plain
        };
        sums[0] = sums[0] * KEEP + seconds;
        sums[1] = sums[1] * KEEP + tokens as f64;
    }
}

pub struct Run<'a> {
    pub limit: usize,
    pub sampling: Sampling,
    pub state: &'a mut u64,
    pub each: &'a mut dyn FnMut(u32) -> bool,
    pub pace: Pace,
}

impl Model {
    pub(super) fn step(
        &mut self,
        token: u32,
        run: &mut Run,
        finish: &mut Finish,
    ) -> Result<Option<u32>, String> {
        if STOPS.contains(&token) {
            finish.ending = Ending::Stop;
            return Ok(None);
        }
        finish.produced += 1;
        if !(run.each)(token) {
            finish.ending = Ending::Halted;
            return Ok(None);
        }
        if finish.produced >= run.limit {
            return Ok(None);
        }
        let start = Instant::now();
        let drafted = self.drafts() && run.pace.wants_draft();
        let before = finish.produced;
        let next = match drafted {
            true => self.guess(token, run, finish)?,
            false => {
                let logits = self.feed(&[token], 1)?;
                Some(pick(&logits, &run.sampling, run.state))
            }
        };
        if self.drafts() {
            run.pace.learn(
                drafted,
                start.elapsed().as_secs_f64(),
                finish.produced - before + 1,
            );
        }
        Ok(next)
    }

    fn guess(
        &mut self,
        token: u32,
        run: &mut Run,
        finish: &mut Finish,
    ) -> Result<Option<u32>, String> {
        let guesses = self.propose(token, (run.limit - finish.produced).min(ROWS - 1))?;
        if guesses.is_empty() {
            let logits = self.feed(&[token], 1)?;
            return Ok(Some(pick(&logits, &run.sampling, run.state)));
        }
        let mut block = vec![token];
        block.extend_from_slice(&guesses);
        let rows = self.verify(&block)?;
        for (index, row) in rows.chunks(VOCABULARY).enumerate() {
            let next = pick(row, &run.sampling, run.state);
            if guesses.get(index) != Some(&next) {
                self.settle(index + 1)?;
                return Ok(Some(next));
            }
            finish.produced += 1;
            if !(run.each)(next) {
                self.settle(index + 1)?;
                finish.ending = Ending::Halted;
                return Ok(None);
            }
            if finish.produced >= run.limit {
                self.settle(index + 2)?;
                return Ok(None);
            }
        }
        Err("the check ran past its own rows; ask again".to_string())
    }
}

#[cfg(test)]
mod tests;
