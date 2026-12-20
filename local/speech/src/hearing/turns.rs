use super::mel::RATE;
use std::collections::VecDeque;

const FRAME: usize = RATE as usize / 50;
const START_FRAMES: usize = 4;
const END_FRAMES: usize = 35;
const BEFORE_FRAMES: usize = 15;
const LEAST_VOICED: usize = 12;
const MOST_FRAMES: usize = 50 * 30;
const ABOVE: f32 = 12.0;
const ABOVE_WHILE_SPEAKING: f32 = 20.0;
const QUIETEST: f32 = -55.0;
const RISE: f32 = 0.02;

#[derive(Debug, Clone, PartialEq)]
pub enum Heard {
    Started,
    Ended(Vec<f32>),
    Dropped,
}

pub struct Turns {
    floor: f32,
    pending: Vec<f32>,
    before: VecDeque<Vec<f32>>,
    held: Vec<f32>,
    talking: bool,
    loud_run: usize,
    quiet_run: usize,
    voiced: usize,
    frames: usize,
    strict: bool,
}

impl Default for Turns {
    fn default() -> Self {
        Turns {
            floor: QUIETEST,
            pending: Vec::new(),
            before: VecDeque::new(),
            held: Vec::new(),
            talking: false,
            loud_run: 0,
            quiet_run: 0,
            voiced: 0,
            frames: 0,
            strict: false,
        }
    }
}

fn loudness(frame: &[f32]) -> f32 {
    let power = frame.iter().map(|sample| sample * sample).sum::<f32>() / frame.len() as f32;
    10.0 * (power + 1e-10).log10()
}

impl Turns {
    pub fn strict(&mut self, speaking: bool) {
        self.strict = speaking;
    }

    pub fn talking(&self) -> bool {
        self.talking
    }

    pub fn feed(&mut self, samples: &[f32]) -> Vec<Heard> {
        self.pending.extend_from_slice(samples);
        let mut found = Vec::new();
        while self.pending.len() >= FRAME {
            let frame: Vec<f32> = self.pending.drain(..FRAME).collect();
            found.extend(self.frame(frame));
        }
        found
    }

    fn loud(&mut self, level: f32) -> bool {
        let above = if self.strict {
            ABOVE_WHILE_SPEAKING
        } else {
            ABOVE
        };
        let loud = level > (self.floor + above).max(QUIETEST + above);
        if !self.talking {
            self.floor = match level < self.floor {
                true => level,
                false => self.floor + (level - self.floor) * RISE,
            };
        }
        loud
    }

    fn frame(&mut self, frame: Vec<f32>) -> Option<Heard> {
        let loud = self.loud(loudness(&frame));
        match self.talking {
            false => self.waiting(frame, loud),
            true => self.listening(frame, loud),
        }
    }

    fn waiting(&mut self, frame: Vec<f32>, loud: bool) -> Option<Heard> {
        self.before.push_back(frame);
        if self.before.len() > BEFORE_FRAMES {
            self.before.pop_front();
        }
        self.loud_run = if loud { self.loud_run + 1 } else { 0 };
        if self.loud_run < START_FRAMES {
            return None;
        }
        self.talking = true;
        self.held = self.before.drain(..).flatten().collect();
        self.frames = self.held.len() / FRAME;
        (self.voiced, self.quiet_run) = (self.loud_run, 0);
        Some(Heard::Started)
    }

    fn listening(&mut self, frame: Vec<f32>, loud: bool) -> Option<Heard> {
        self.held.extend(frame);
        self.frames += 1;
        match loud {
            true => (self.voiced, self.quiet_run) = (self.voiced + 1, 0),
            false => self.quiet_run += 1,
        }
        if self.quiet_run < END_FRAMES && self.frames < MOST_FRAMES {
            return None;
        }
        self.talking = false;
        self.loud_run = 0;
        let held = std::mem::take(&mut self.held);
        match self.voiced >= LEAST_VOICED {
            true => Some(Heard::Ended(held)),
            false => Some(Heard::Dropped),
        }
    }
}

#[cfg(test)]
mod tests;
