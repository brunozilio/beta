use super::{Fold, Model, VOCABULARY};
use crate::gdn::TAPE;
use crate::gpu::{Batch, words};
use crate::scratch::{READS, WIDTH};
use crate::top::{Ranked, Top};

const NONE: u32 = u32::MAX;

fn bits(values: impl Iterator<Item = u32>) -> Vec<f32> {
    values.map(f32::from_bits).collect()
}

pub fn shape(parents: &[Option<usize>]) -> Result<Vec<f32>, String> {
    let mut rows: Vec<[u32; 4]> = Vec::with_capacity(parents.len());
    for (index, parent) in parents.iter().enumerate() {
        let row = match parent {
            None if index == 0 => [NONE, 0, 1, 0],
            Some(parent) if *parent < index => {
                let [_, depth, mask, _] = rows[*parent];
                [*parent as u32, depth + 1, mask | (1 << index), 0]
            }
            _ => return Err("a checked row must follow its parent; report this".to_string()),
        };
        rows.push(row);
    }
    Ok(bits(rows.into_iter().flatten()))
}

fn chained(parents: &[Option<usize>]) -> bool {
    parents
        .iter()
        .enumerate()
        .all(|(index, parent)| *parent == index.checked_sub(1))
}

impl Model {
    pub fn verify(
        &mut self,
        tokens: &[u32],
        parents: &[Option<usize>],
    ) -> Result<Vec<Ranked>, String> {
        if tokens.is_empty() || tokens.len() > TAPE || parents.len() != tokens.len() {
            return Err(format!(
                "verify 1 to {TAPE} tokens at a time, each with its parent"
            ));
        }
        let tree = shape(parents)?;
        if self.logits.words() < tokens.len() * VOCABULARY {
            self.logits = self.device.zeros(tokens.len() * VOCABULARY)?;
        }
        if !chained(parents) {
            self.scratch.tree.write(&tree)?;
            self.parents = parents.to_vec();
        }
        self.tokens.extend_from_slice(tokens);
        self.unsettled = tokens.len();
        let ranked = self.chunk(tokens.len(), 0, true, true);
        self.parents.clear();
        Ok(Top::split(&ranked?))
    }

    pub fn settle(&mut self, path: &[usize]) -> Result<(), String> {
        let count = std::mem::take(&mut self.unsettled);
        let kept = path.len().min(count);
        let first = self.tokens.len() - count;
        let block = self.tokens.split_off(first);
        let mut chosen = Vec::with_capacity(kept);
        for row in &path[..kept] {
            chosen.push(
                *block
                    .get(*row)
                    .ok_or("a kept row is outside the check; report this")?,
            );
        }
        self.tokens.extend(chosen);
        let moved = path[..kept]
            .iter()
            .enumerate()
            .any(|(depth, row)| depth != *row);
        if moved {
            self.scratch
                .path
                .write(&bits(path.iter().map(|row| *row as u32)))?;
        }
        let tape = self.tape;
        self.unfolded = Some(Fold {
            kept,
            first,
            moved,
            tape,
        });
        self.uncommitted = Some((kept, first));
        Ok(())
    }

    pub(crate) fn fold(
        &self,
        batch: &Batch,
        fresh: Option<Fold>,
        stale: Option<Fold>,
        keep: bool,
    ) -> Result<Option<Fold>, String> {
        let mut pending = stale;
        if let Some(fold) = fresh {
            if let Some(old) = pending.take() {
                self.recur(batch, &old)?;
            }
            self.others(batch, &fold)?;
            pending = Some(fold);
        }
        match (keep, pending) {
            (false, Some(fold)) => self.recur(batch, &fold).map(|()| None),
            (_, pending) => Ok(pending),
        }
    }

    fn recur(&self, batch: &Batch, fold: &Fold) -> Result<(), String> {
        let s = &self.scratch;
        for (layer, state) in self.layers.iter().zip(&self.states) {
            layer.recur(batch, s, state, fold)?;
        }
        Ok(())
    }

    fn others(&self, batch: &Batch, fold: &Fold) -> Result<(), String> {
        let s = &self.scratch;
        for (layer, state) in self.layers.iter().zip(&self.states) {
            layer.settle(batch, s, state, fold)?;
        }
        self.ple.settle(batch, s, &self.history, fold)?;
        if !fold.moved || !self.capturing {
            return Ok(());
        }
        let width = READS.len() * WIDTH;
        let shape = [[width.div_ceil(256), 1], [256, 1]];
        let place = words(&[fold.kept, width]);
        batch.call("compact_rows", shape, &[&s.capture, &s.path], &place)
    }

    pub(crate) fn flush(&mut self) -> Result<(), String> {
        let (fresh, stale) = (self.unfolded.take(), self.deferred.take());
        if fresh.is_none() && stale.is_none() {
            return Ok(());
        }
        let batch = self.device.batch()?;
        self.fold(&batch, fresh, stale, false)?;
        batch.finish()
    }
}

#[cfg(test)]
mod tests;
