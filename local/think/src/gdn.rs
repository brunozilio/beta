use crate::gguf::Gguf;
use crate::gpu::{Batch, Device, words};
use crate::model::Fold;
use crate::scratch::{Scratch, WIDTH};
use crate::weights::{Matrix, ROUNDED, Step, tiled, vector};
use apple::gpu::Buffer;

const PACKED: usize = 12288;
const CHANNELS: usize = 8192;
const VALUES: usize = 32;
const DIM: usize = 128;
const KEYS: usize = 16;

pub struct Gdn {
    packed: Matrix,
    pair: Matrix,
    taps: Buffer,
    bias: Buffer,
    decay: Buffer,
    norm: Buffer,
    out: Matrix,
}

pub const TAPE: usize = 16;
const REPLAYED: usize = 2;

pub struct Tape {
    packed: Buffer,
    conv: Buffer,
    q: Buffer,
    k: Buffer,
    steps: Buffer,
}

pub struct Recurrence {
    pub conv: Buffer,
    pub state: Buffer,
    tape: Tape,
}

struct Rows<'a> {
    packed: &'a Buffer,
    conv: &'a Buffer,
    q: &'a Buffer,
    k: &'a Buffer,
    steps: &'a Buffer,
}

impl Recurrence {
    pub fn open(device: &Device) -> Result<Recurrence, String> {
        Ok(Recurrence {
            conv: device.zeros(3 * CHANNELS)?,
            state: device.zeros(VALUES * DIM * DIM)?,
            tape: Tape {
                packed: device.zeros(TAPE * PACKED)?,
                conv: device.zeros(TAPE * CHANNELS)?,
                q: device.zeros(TAPE * KEYS * DIM)?,
                k: device.zeros(TAPE * KEYS * DIM)?,
                steps: device.zeros(TAPE * VALUES * 2)?,
            },
        })
    }

    pub fn clear(&mut self) {
        self.conv.bytes().fill(0);
        self.state.bytes().fill(0);
    }

    pub fn save(&mut self) -> Vec<u8> {
        let mut saved = self.conv.bytes().to_vec();
        saved.extend_from_slice(self.state.bytes());
        saved
    }

    pub fn load(&mut self, saved: &[u8]) {
        let conv = self.conv.bytes();
        let (head, tail) = saved.split_at(conv.len().min(saved.len()));
        if head.len() == conv.len() {
            conv.copy_from_slice(head);
        }
        let state = self.state.bytes();
        if state.len() == tail.len() {
            state.copy_from_slice(tail);
        }
    }
}

fn step<'a>(x: &'a Buffer, y: &'a Buffer, count: usize, strides: [usize; 2]) -> Step<'a> {
    Step {
        x,
        y,
        count,
        x_stride: strides[0],
        y_stride: strides[1],
        mode: ROUNDED,
        skip: 0,
    }
}

fn rows<'a>(s: &'a Scratch, memory: &'a Recurrence, speculative: bool) -> Rows<'a> {
    let tape = &memory.tape;
    match speculative {
        false => Rows {
            packed: &s.packed,
            conv: &s.conv,
            q: &s.q,
            k: &s.k,
            steps: &s.steps,
        },
        true => Rows {
            packed: &tape.packed,
            conv: &tape.conv,
            q: &tape.q,
            k: &tape.k,
            steps: &tape.steps,
        },
    }
}

impl Gdn {
    pub fn open(gguf: &Gguf, device: &Device, layer: usize) -> Result<Gdn, String> {
        let name = |part: &str| format!("blk.{layer}.{part}");
        Ok(Gdn {
            packed: tiled(gguf, device, &name("attn_qkv_gate.weight"))?,
            pair: tiled(gguf, device, &name("ssm_beta_alpha.weight"))?,
            taps: vector(gguf, device, &name("ssm_conv1d.weight"))?,
            bias: vector(gguf, device, &name("ssm_dt.bias"))?,
            decay: vector(gguf, device, &name("ssm_a"))?,
            norm: vector(gguf, device, &name("ssm_norm.weight"))?,
            out: tiled(gguf, device, &name("ssm_out.weight"))?,
        })
    }

    pub fn run(
        &self,
        batch: &Batch,
        s: &Scratch,
        memory: &Recurrence,
        at: [usize; 3],
    ) -> Result<(), String> {
        let [count, speculative, branched] = at;
        let rows = rows(s, memory, speculative != 0);
        let n = words(&[count, usize::from(speculative == 0), branched]);
        self.packed.apply(
            batch,
            &step(&s.h, rows.packed, count, [WIDTH, PACKED]),
            PACKED,
        )?;
        self.pair
            .apply(batch, &step(&s.h, &s.pair, count, [WIDTH, 64]), 64)?;
        let conv = [
            rows.packed,
            &self.taps,
            &memory.conv,
            rows.conv,
            &s.tree,
            &s.path,
        ];
        batch.call("gdn_conv", [[CHANNELS / 256, 1], [256, 1]], &conv, &n)?;
        batch.call(
            "gdn_keys",
            [[KEYS * 2, count], [DIM, 1]],
            &[rows.conv, rows.q, rows.k],
            &n,
        )?;
        let gates = [&s.pair, &self.bias, &self.decay, rows.steps];
        batch.call("gdn_gates", [[1, count], [VALUES, 1]], &gates, &n)?;
        let delta = [
            rows.conv,
            rows.q,
            rows.k,
            rows.steps,
            &memory.state,
            &s.heads,
            &s.tree,
            &s.path,
        ];
        batch.call("gdn_delta", [[DIM / 8, VALUES], [256, 1]], &delta, &n)?;
        let norm = [&s.heads, rows.packed, &self.norm, &s.out];
        batch.call("gdn_norm", [[VALUES, count], [DIM, 1]], &norm, &n)?;
        let width = VALUES * DIM;
        self.out.apply(
            batch,
            &step(&s.out, &s.branch, count, [width, WIDTH]),
            WIDTH,
        )
    }

    pub fn settle(
        &self,
        batch: &Batch,
        s: &Scratch,
        memory: &Recurrence,
        fold: &Fold,
    ) -> Result<(), String> {
        let tape = &memory.tape;
        let n = words(&[fold.kept, 1, if fold.moved { REPLAYED } else { 0 }]);
        let conv = [
            &tape.packed,
            &self.taps,
            &memory.conv,
            &s.conv,
            &s.tree,
            &s.path,
        ];
        batch.call("gdn_conv", [[CHANNELS / 256, 1], [256, 1]], &conv, &n)?;
        let delta = [
            &tape.conv,
            &tape.q,
            &tape.k,
            &tape.steps,
            &memory.state,
            &s.heads,
            &s.tree,
            &s.path,
        ];
        batch.call("gdn_delta", [[DIM / 8, VALUES], [256, 1]], &delta, &n)
    }
}
