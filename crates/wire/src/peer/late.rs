use json::Value;
use std::collections::VecDeque;

pub(super) const KEPT: usize = 1024;

#[derive(Debug, Clone, PartialEq)]
pub struct Late {
    pub method: String,
    pub params: Value,
}

#[derive(Default)]
pub(super) struct Abandoned {
    held: VecDeque<(u64, Late)>,
}

impl Abandoned {
    pub(super) fn keep(&mut self, id: u64, late: Late) {
        if self.held.len() >= KEPT {
            self.held.pop_front();
        }
        self.held.push_back((id, late));
    }

    pub(super) fn take(&mut self, id: u64) -> Option<Late> {
        let index = self.held.iter().position(|(held, _)| *held == id)?;
        self.held.remove(index).map(|(_, late)| late)
    }

    pub(super) fn clear(&mut self) {
        self.held.clear();
    }
}

#[cfg(test)]
mod tests;
