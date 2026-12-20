use crate::attend::{Attend, Cache};
use crate::experts::Experts;
use crate::gdn::{Gdn, Recurrence};
use crate::gguf::Gguf;
use crate::gpu::{Batch, Device};
use crate::mix::Mix;
use crate::scratch::Scratch;

enum Mixer {
    Gdn(Gdn),
    Attend(Attend),
}

pub enum State {
    Gdn(Recurrence),
    Attend(Cache),
}

pub struct Layer {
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
}

impl Layer {
    pub fn open(gguf: &Gguf, device: &Device, index: usize) -> Result<Layer, String> {
        let mixer = match attends(index) {
            true => Mixer::Attend(Attend::open(gguf, device, index)?),
            false => Mixer::Gdn(Gdn::open(gguf, device, index)?),
        };
        Ok(Layer {
            first: Mix::open(gguf, device, &format!("blk.{index}.hc_attn"))?,
            mixer,
            second: Mix::open(gguf, device, &format!("blk.{index}.hc_ffn"))?,
            experts: Experts::open(gguf, device, index)?,
        })
    }

    pub fn run(
        &self,
        batch: &Batch,
        s: &Scratch,
        state: &State,
        at: [usize; 3],
    ) -> Result<(), String> {
        let [first, count, pending] = at;
        self.first.run(batch, s, count, pending == 1)?;
        match (&self.mixer, state) {
            (Mixer::Gdn(gdn), State::Gdn(memory)) => gdn.run(batch, s, memory, count)?,
            (Mixer::Attend(attend), State::Attend(cache)) => {
                attend.run(batch, s, cache, [first, count])?
            }
            _ => return Err("a layer lost its memory; load the model again".to_string()),
        }
        self.second.run(batch, s, count, true)?;
        self.experts.run(batch, s, count)
    }
}
