mod layer;
mod words;

pub use words::tokens;

use crate::gguf::{Gguf, Piece};
use crate::gpu::Device;
use crate::mix::{Mix, combine};
use crate::numbers::five_k;
use crate::ple::{Ple, history};
use crate::scratch::{CHUNK, STREAMS, Scratch, WIDTH};
use crate::weights::{Matrix, RAW, Step, matrix};
use apple::gpu::Buffer;
use layer::{Layer, State};
use std::path::Path;

pub const VOCABULARY: usize = 248_320;
const LAYERS: usize = 40;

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
    tokens: Vec<u32>,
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
            output: matrix(&gguf, &device, "output.weight")?,
            embed: gguf.piece("token_embd.weight")?.clone(),
            ple: Ple::open(&gguf, &device)?,
            scratch: Scratch::open(&device)?,
            history: history(&device)?,
            logits: device.zeros(VOCABULARY)?,
            states,
            layers,
            device,
            gguf,
            tokens: Vec::new(),
            capacity,
        })
    }

    pub fn tokens(&self) -> &[u32] {
        &self.tokens
    }

    pub fn forget(&mut self) {
        self.tokens.clear();
        self.history.bytes().fill(0);
        self.states.iter_mut().for_each(State::clear);
    }

    pub fn feed(&mut self, tokens: &[u32], wanted: usize) -> Result<Vec<f32>, String> {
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
            logits.extend(self.chunk(piece.len(), skip)?);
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

    fn chunk(&mut self, count: usize, skip: usize) -> Result<Vec<f32>, String> {
        self.embed(count)?;
        let first = self.tokens.len() - count;
        let batch = self.device.batch()?;
        let s = &self.scratch;
        for (index, (layer, state)) in self.layers.iter().zip(&self.states).enumerate() {
            if index == 1 {
                combine(&batch, s, count)?;
                self.ple.run(&batch, s, &self.history, count)?;
            }
            let pending = usize::from(index > 1);
            layer.run(&batch, s, state, [first, count, pending])?;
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
        }
        batch.finish()?;
        self.logits.read(rows * VOCABULARY)
    }
}
