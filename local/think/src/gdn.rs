use crate::gguf::Gguf;
use crate::gpu::{Batch, Device, words};
use crate::model::{Fold, Spot};
use crate::scratch::{Scratch, WIDTH};
use crate::weights::{Matrix, ROUNDED, Step, stacked, tiled, vector};
use apple::gpu::Buffer;

pub const PACKED: usize = 12352;
const CHANNELS: usize = 8192;
const VALUES: usize = 32;
const DIM: usize = 128;
const KEYS: usize = 16;

pub struct Gdn {
    packed: Matrix,
    taps: Buffer,
    bias: Buffer,
    decay: Buffer,
    norm: Buffer,
    out: Matrix,
}

pub const TAPE: usize = 16;
const REPLAYED: usize = 2;

pub struct Tape {
    gates: Buffer,
    packed: Buffer,
    conv: Buffer,
    q: Buffer,
    k: Buffer,
}

pub struct Recurrence {
    pub conv: Buffer,
    pub state: Buffer,
    tapes: [Tape; 2],
}

struct Rows<'a> {
    gates: &'a Buffer,
    packed: &'a Buffer,
    conv: &'a Buffer,
    q: &'a Buffer,
    k: &'a Buffer,
}

impl Tape {
    fn open(device: &Device) -> Result<Tape, String> {
        Ok(Tape {
            gates: device.zeros(TAPE * VALUES * 2)?,
            packed: device.zeros(TAPE * PACKED)?,
            conv: device.zeros(TAPE * CHANNELS)?,
            q: device.zeros(TAPE * KEYS * DIM)?,
            k: device.zeros(TAPE * KEYS * DIM)?,
        })
    }
}

impl Recurrence {
    pub fn open(device: &Device) -> Result<Recurrence, String> {
        Ok(Recurrence {
            conv: device.zeros(3 * CHANNELS)?,
            state: device.zeros(VALUES * DIM * DIM)?,
            tapes: [Tape::open(device)?, Tape::open(device)?],
        })
    }

    fn tape(&self, index: usize) -> &Tape {
        &self.tapes[index % 2]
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

fn folded(fold: Option<&Fold>) -> [usize; 2] {
    fold.map_or([0, 0], |fold| [fold.kept, replayed(fold)])
}

fn replayed(fold: &Fold) -> usize {
    match fold.moved {
        true => REPLAYED,
        false => 0,
    }
}

fn rows<'a>(s: &'a Scratch, memory: &'a Recurrence, at: &Spot) -> Rows<'a> {
    let tape = memory.tape(at.tape);
    match at.speculative {
        false => Rows {
            gates: &s.gates,
            packed: &s.packed,
            conv: &s.conv,
            q: &s.q,
            k: &s.k,
        },
        true => Rows {
            gates: &tape.gates,
            packed: &tape.packed,
            conv: &tape.conv,
            q: &tape.q,
            k: &tape.k,
        },
    }
}

impl Gdn {
    pub fn open(gguf: &Gguf, device: &Device, layer: usize) -> Result<Gdn, String> {
        let name = |part: &str| format!("blk.{layer}.{part}");
        Ok(Gdn {
            packed: stacked(
                gguf,
                device,
                &[
                    &name("attn_qkv_gate.weight"),
                    &name("ssm_beta_alpha.weight"),
                ],
            )?,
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
        at: &Spot,
    ) -> Result<(), String> {
        let count = at.count;
        let rows = rows(s, memory, at);
        let fold = at.fold.as_ref().filter(|_| at.speculative);
        let before = memory.tape(fold.map_or(at.tape, |fold| fold.tape));
        let [kept, mode] = folded(fold);
        let store = usize::from(!at.speculative);
        let n = words(&[count, store, usize::from(at.branched), kept, mode]);
        self.packed.apply(
            batch,
            &step(&s.h, rows.packed, count, [WIDTH, PACKED]),
            PACKED,
        )?;
        let conv = [
            rows.packed,
            &self.taps,
            &memory.conv,
            rows.conv,
            &s.tree,
            &s.path,
            &before.packed,
        ];
        batch.call("gdn_conv", [[CHANNELS / 256, 1], [256, 1]], &conv, &n)?;
        batch.call(
            "gdn_keys",
            [[KEYS * 2, count], [DIM, 1]],
            &[rows.conv, rows.q, rows.k],
            &n,
        )?;
        let delta = [
            rows.conv,
            rows.packed,
            &self.bias,
            &self.decay,
            &memory.state,
            &s.heads,
            &s.tree,
            &s.path,
            rows.q,
            rows.k,
            &before.conv,
            &before.gates,
            &before.k,
            rows.gates,
        ];
        let kernel = match at.branched {
            true => "gdn_tree",
            false => "gdn_delta",
        };
        batch.call(kernel, [[DIM / 8, VALUES], [256, 1]], &delta, &n)?;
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
        let tape = memory.tape(fold.tape);
        let n = words(&[fold.kept, 1, replayed(fold), 0, 0]);
        let conv = [
            &tape.packed,
            &self.taps,
            &memory.conv,
            &s.conv,
            &s.tree,
            &s.path,
            &tape.packed,
        ];
        batch.call("gdn_conv", [[CHANNELS / 256, 1], [256, 1]], &conv, &n)?;
        let delta = [
            &tape.conv,
            &tape.packed,
            &self.bias,
            &self.decay,
            &memory.state,
            &s.heads,
            &s.tree,
            &s.path,
            &tape.q,
            &tape.k,
            &tape.conv,
            &tape.gates,
            &tape.k,
            &tape.gates,
        ];
        batch.call("gdn_delta", [[DIM / 8, VALUES], [256, 1]], &delta, &n)
    }
}
