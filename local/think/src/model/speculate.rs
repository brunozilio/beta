use super::{Model, VOCABULARY};
use crate::draft::{Draft, Guess, MASK, ROWS, lookup, vocabulary};
use crate::numbers::five_k;
use crate::scratch::WIDTH;
use std::path::Path;

impl Model {
    pub fn attach(&mut self, path: &Path) -> Result<(), String> {
        let draft = Draft::open(path, &self.device, VOCABULARY)?;
        self.mask = self.embedding(MASK)?;
        self.draft = Some(draft);
        self.capturing = true;
        Ok(())
    }

    pub fn drafts(&self) -> bool {
        self.draft.is_some()
    }

    fn embedding(&self, token: u32) -> Result<Vec<f32>, String> {
        let row_bytes = self.embed.kind.row_bytes(WIDTH);
        let mut bytes = vec![0; row_bytes];
        self.gguf
            .read(&self.embed, token as usize * row_bytes, &mut bytes)?;
        Ok(five_k(&bytes))
    }

    pub fn propose(&mut self, anchor: u32, most: usize) -> Result<Vec<Guess>, String> {
        if most == 0 {
            return Ok(Vec::new());
        }
        let mut rows = self.embedding(anchor)?;
        for _ in 1..ROWS {
            rows.extend_from_slice(&self.mask);
        }
        let position = self.tokens.len();
        let width = vocabulary(&self.tokens, anchor).rows(VOCABULARY);
        let chain = lookup(&self.tokens, anchor);
        let unfolded = self.unfolded.take();
        let Some(draft) = self.draft.as_mut() else {
            return Ok(Vec::new());
        };
        draft.input(&rows)?;
        let batch = self.device.batch()?;
        let Some(draft) = self.draft.as_ref() else {
            return Ok(Vec::new());
        };
        self.fold(&batch, unfolded)?;
        if let Some((count, at)) = self.uncommitted.take() {
            draft.commit(&batch, &self.scratch.capture, count, at)?;
        }
        draft.propose(&batch, &self.output, position, width)?;
        batch.finish()?;
        let (ranked, picked) = draft.read()?;
        draft.choose(&ranked, &picked, anchor, (most, &chain))
    }
}
