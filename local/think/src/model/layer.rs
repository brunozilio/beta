use crate::attend::{Attend, Cache};
use crate::experts::Experts;
use crate::gdn::{Gdn, Recurrence};
use crate::gguf::Gguf;
use crate::gpu::words;
use crate::gpu::{Batch, Device};
use crate::mix::Mix;
use crate::scratch::{READS, Scratch, WIDTH};

enum Mixer {
    Gdn(Gdn),
    Attend(Attend),
}

pub enum State {
    Gdn(Recurrence),
    Attend(Cache),
}

pub struct Spot {
    pub first: usize,
    pub count: usize,
    pub pending: bool,
    pub speculative: bool,
    pub capture: bool,
    pub branched: bool,
    pub tape: usize,
    pub fold: Option<Fold>,
}

#[derive(Clone, Copy)]
pub struct Fold {
    pub kept: usize,
    pub first: usize,
    pub moved: bool,
    pub tape: usize,
}

pub struct Layer {
    index: usize,
    first: Mix,
    mixer: Mixer,
    second: Mix,
    experts: Experts,
}

fn attends(index: usize) -> bool {
    (index + 1).is_multiple_of(4)
}

impl State {
    pub fn open(device: &Device, index: usize, capacity: usize) -> Result<State, String> {
        match attends(index) {
            true => Ok(State::Attend(Cache::open(device, capacity)?)),
            false => Ok(State::Gdn(Recurrence::open(device)?)),
        }
    }

    pub fn clear(&mut self) {
        if let State::Gdn(recurrence) = self {
            recurrence.clear();
        }
    }

    pub fn save(&mut self) -> Vec<u8> {
        match self {
            State::Gdn(recurrence) => recurrence.save(),
            State::Attend(_) => Vec::new(),
        }
    }

    pub fn load(&mut self, saved: &[u8]) {
        if let State::Gdn(recurrence) = self {
            recurrence.load(saved);
        }
    }
}

impl Layer {
    pub fn open(gguf: &Gguf, device: &Device, index: usize) -> Result<Layer, String> {
        let mixer = match attends(index) {
            true => Mixer::Attend(Attend::open(gguf, device, index)?),
            false => Mixer::Gdn(Gdn::open(gguf, device, index)?),
        };
        Ok(Layer {
            index,
            first: Mix::open(gguf, device, &format!("blk.{index}.hc_attn"))?,
            mixer,
            second: Mix::open(gguf, device, &format!("blk.{index}.hc_ffn"))?,
            experts: Experts::open(gguf, device, index)?,
        })
    }

    pub fn run(&self, batch: &Batch, s: &Scratch, state: &State, at: &Spot) -> Result<(), String> {
        self.first.run(batch, s, at.count, at.pending)?;
        if let Some(slot) = READS.iter().position(|read| *read == self.index)
            && at.capture
        {
            let place = words(&[WIDTH, READS.len() * WIDTH, slot * WIDTH]);
            let shape = [[WIDTH / 256, at.count], [256, 1]];
            batch.call("copy_rows", shape, &[&s.h, &s.capture], &place)?;
        }
        match (&self.mixer, state) {
            (Mixer::Gdn(gdn), State::Gdn(memory)) => gdn.run(batch, s, memory, at)?,
            (Mixer::Attend(attend), State::Attend(cache)) => attend.run(
                batch,
                s,
                cache,
                [at.first, at.count, usize::from(at.branched)],
            )?,
            _ => return Err("a layer lost its memory; load the model again".to_string()),
        }
        self.second.run(batch, s, at.count, true)?;
        self.experts.run(batch, s, at.count)
    }

    pub fn settle(
        &self,
        batch: &Batch,
        s: &Scratch,
        state: &State,
        fold: &Fold,
    ) -> Result<(), String> {
        match (&self.mixer, state) {
            (Mixer::Attend(_), State::Attend(cache)) if fold.moved => cache.settle(batch, s, fold),
            _ => Ok(()),
        }
    }

    pub fn recur(
        &self,
        batch: &Batch,
        s: &Scratch,
        state: &State,
        fold: &Fold,
    ) -> Result<(), String> {
        match (&self.mixer, state) {
            (Mixer::Gdn(gdn), State::Gdn(memory)) => gdn.settle(batch, s, memory, fold),
            _ => Ok(()),
        }
    }
}
