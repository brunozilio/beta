mod layer;
mod mark;
mod speculate;
mod words;

pub use mark::Mark;
pub use words::tokens;

use crate::draft::Draft;
use crate::gdn::TAPE;
use crate::gguf::{Gguf, Piece};
use crate::gpu::{Batch, Device};
use crate::mix::{Mix, combine};
use crate::numbers::five_k;
use crate::ple::{Ple, history};
use crate::scratch::{CHUNK, STREAMS, Scratch, WIDTH};
use crate::top::{Ranked, Top};
use crate::weights::{Matrix, RAW, Step, tiled};
use apple::gpu::Buffer;
use layer::{Layer, Spot, State};
use std::path::Path;

pub const VOCABULARY: usize = 248_320;
const LAYERS: usize = 40;
const EARLY: usize = 1;

pub struct Model {
    gguf: Gguf,
    device: Device,
    layers: Vec<Layer>,
    head: Mix,
    output: Matrix,
    embed: Piece,
    ple: Ple,
    scratch: Scratch,
    states: Vec<State>,
    history: Buffer,
    logits: Buffer,
    top: Top,
    pub(crate) tokens: Vec<u32>,
    pub(crate) saved: Option<Mark>,
    pub(crate) capturing: bool,
    unsettled: usize,
    pub(crate) unfolded: Option<usize>,
    draft: Option<Draft>,
    mask: Vec<f32>,
    pub(crate) uncommitted: Option<(usize, usize)>,
    capacity: usize,
}

impl Model {
    pub fn open(path: &Path, capacity: usize) -> Result<Model, String> {
        let gguf = Gguf::open(path)?;
        let device = Device::open()?;
        let mut layers = Vec::with_capacity(LAYERS);
        let mut states = Vec::with_capacity(LAYERS);
        for index in 0..LAYERS {
            layers.push(Layer::open(&gguf, &device, index)?);
            states.push(State::open(&device, index, capacity)?);
        }
        Ok(Model {
            head: Mix::open(&gguf, &device, "output_hc")?,
            output: tiled(&gguf, &device, "output.weight")?,
            embed: gguf.piece("token_embd.weight")?.clone(),
            ple: Ple::open(&gguf, &device)?,
            scratch: Scratch::open(&device)?,
            history: history(&device)?,
            logits: device.zeros(VOCABULARY)?,
            top: Top::open(&device, TAPE, VOCABULARY)?,
            states,
            layers,
            device,
            gguf,
            tokens: Vec::new(),
            saved: None,
            capturing: false,
            unsettled: 0,
            unfolded: None,
            draft: None,
            mask: Vec::new(),
            uncommitted: None,
            capacity,
        })
    }

    pub fn tokens(&self) -> &[u32] {
        &self.tokens
    }

    pub fn forget(&mut self) {
        self.tokens.clear();
        self.uncommitted = None;
        self.unfolded = None;
        self.history.bytes().fill(0);
        self.states.iter_mut().for_each(State::clear);
    }

    pub fn feed(&mut self, tokens: &[u32], wanted: usize) -> Result<Vec<f32>, String> {
        self.pass(tokens, wanted, false)
    }

    pub fn rank(&mut self, tokens: &[u32]) -> Result<Ranked, String> {
        let ranked = self.pass(tokens, 1, true)?;
        Ok(Top::split(&ranked).into_iter().next().unwrap_or_default())
    }

    fn pass(&mut self, tokens: &[u32], wanted: usize, ranked: bool) -> Result<Vec<f32>, String> {
        let wanted = wanted.min(tokens.len());
        if self.logits.words() < wanted * VOCABULARY {
            self.logits = self.device.zeros(wanted * VOCABULARY)?;
        }
        let mut logits = Vec::with_capacity(wanted * VOCABULARY);
        let tail = tokens.len() - wanted;
        for (index, piece) in tokens.chunks(CHUNK).enumerate() {
            let start = index * CHUNK;
            let skip = tail.saturating_sub(start).min(piece.len());
            self.tokens.extend_from_slice(piece);
            logits.extend(self.chunk(piece.len(), skip, false, ranked)?);
        }
        Ok(logits)
    }

    fn embed(&mut self, count: usize) -> Result<(), String> {
        let first = self.tokens.len() - count;
        let row_bytes = self.embed.kind.row_bytes(WIDTH);
        let mut bytes = vec![0; row_bytes];
        let mut streams = Vec::with_capacity(count * WIDTH * STREAMS);
        for token in &self.tokens[first..] {
            self.gguf
                .read(&self.embed, *token as usize * row_bytes, &mut bytes)?;
            let row = five_k(&bytes);
            (0..STREAMS).for_each(|_| streams.extend_from_slice(&row));
        }
        self.scratch.x.write(&streams)?;
        let found = self.ple.gather(&self.gguf, &self.tokens, first, count)?;
        self.scratch.found.write(&found)
    }

    pub fn verify(&mut self, tokens: &[u32]) -> Result<Vec<Ranked>, String> {
        if tokens.is_empty() || tokens.len() > TAPE {
            return Err(format!("verify 1 to {TAPE} tokens at a time"));
        }
        if self.logits.words() < tokens.len() * VOCABULARY {
            self.logits = self.device.zeros(tokens.len() * VOCABULARY)?;
        }
        self.tokens.extend_from_slice(tokens);
        self.unsettled = tokens.len();
        let ranked = self.chunk(tokens.len(), 0, true, true)?;
        Ok(Top::split(&ranked))
    }

    pub fn settle(&mut self, kept: usize) -> Result<(), String> {
        let count = std::mem::take(&mut self.unsettled);
        let kept = kept.min(count);
        self.unfolded = Some(kept);
        self.tokens.truncate(self.tokens.len() - count + kept);
        self.uncommitted = Some((kept, self.tokens.len() - kept));
        Ok(())
    }

    pub(crate) fn fold(&self, batch: &Batch, kept: Option<usize>) -> Result<(), String> {
        let Some(kept) = kept else { return Ok(()) };
        for (layer, state) in self.layers.iter().zip(&self.states) {
            layer.settle(batch, &self.scratch, state, kept)?;
        }
        self.ple.settle(batch, &self.history, kept)
    }

    pub(crate) fn flush(&mut self) -> Result<(), String> {
        let kept = self.unfolded.take();
        if kept.is_none() {
            return Ok(());
        }
        let batch = self.device.batch()?;
        self.fold(&batch, kept)?;
        batch.finish()
    }

    fn chunk(
        &mut self,
        count: usize,
        skip: usize,
        speculative: bool,
        ranked: bool,
    ) -> Result<Vec<f32>, String> {
        self.embed(count)?;
        let first = self.tokens.len() - count;
        let unfolded = self.unfolded.take();
        let mut batch = self.device.batch()?;
        self.fold(&batch, unfolded)?;
        let s = &self.scratch;
        if let (Some(draft), Some((rows, at))) = (self.draft.as_ref(), self.uncommitted.take()) {
            draft.commit(&batch, &s.capture, rows, at)?;
        }
        for (index, (layer, state)) in self.layers.iter().zip(&self.states).enumerate() {
            if index == 1 {
                combine(&batch, s, count)?;
                self.ple
                    .run(&batch, s, &self.history, [count, usize::from(speculative)])?;
            }
            let spot = Spot {
                first,
                count,
                pending: index > 1,
                speculative,
                capture: self.capturing,
            };
            layer.run(&batch, s, state, &spot)?;
            if index == EARLY {
                batch.submit()?;
            }
        }
        let rows = count - skip;
        if rows > 0 {
            self.head.run(&batch, s, count, true)?;
            let step = Step {
                x: &s.h,
                y: &self.logits,
                count: rows,
                x_stride: WIDTH,
                y_stride: VOCABULARY,
                mode: RAW,
                skip,
            };
            self.output.apply(&batch, &step, VOCABULARY)?;
            if ranked {
                let shape = [rows, VOCABULARY, VOCABULARY];
                self.top.run(&batch, &self.logits, shape)?;
            }
        }
        if let Some(draft) = self.draft.as_ref().filter(|_| !speculative) {
            draft.commit(&batch, &s.capture, count, first)?;
        }
        batch.finish()?;
        match ranked {
            true => self.top.read(rows),
            false => self.logits.read(rows * VOCABULARY),
        }
    }
}
