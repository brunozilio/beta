use crate::gguf::Gguf;
use crate::gpu::{Batch, Device, words};
use crate::scratch::{Scratch, WIDTH};
use crate::weights::{Matrix, ROUNDED, Step, matrix, vector};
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

pub struct Recurrence {
    pub conv: Buffer,
    pub state: Buffer,
}

impl Recurrence {
    pub fn open(device: &Device) -> Result<Recurrence, String> {
        Ok(Recurrence {
            conv: device.zeros(3 * CHANNELS)?,
            state: device.zeros(VALUES * DIM * DIM)?,
        })
    }

    pub fn clear(&mut self) {
        self.conv.bytes().fill(0);
        self.state.bytes().fill(0);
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

impl Gdn {
    pub fn open(gguf: &Gguf, device: &Device, layer: usize) -> Result<Gdn, String> {
        let name = |part: &str| format!("blk.{layer}.{part}");
        Ok(Gdn {
            packed: matrix(gguf, device, &name("attn_qkv_gate.weight"))?,
            pair: matrix(gguf, device, &name("ssm_beta_alpha.weight"))?,
            taps: vector(gguf, device, &name("ssm_conv1d.weight"))?,
            bias: vector(gguf, device, &name("ssm_dt.bias"))?,
            decay: vector(gguf, device, &name("ssm_a"))?,
            norm: vector(gguf, device, &name("ssm_norm.weight"))?,
            out: matrix(gguf, device, &name("ssm_out.weight"))?,
        })
    }

    pub fn run(
        &self,
        batch: &Batch,
        s: &Scratch,
        memory: &Recurrence,
        count: usize,
    ) -> Result<(), String> {
        let n = words(&[count]);
        self.packed.apply(
            batch,
            &step(&s.h, &s.packed, count, [WIDTH, PACKED]),
            PACKED,
        )?;
        self.pair
            .apply(batch, &step(&s.h, &s.pair, count, [WIDTH, 64]), 64)?;
        let conv = [&s.packed, &self.taps, &memory.conv, &s.conv];
        batch.call("gdn_conv", [[CHANNELS / 256, 1], [256, 1]], &conv, &n)?;
        batch.call(
            "gdn_keys",
            [[KEYS * 2, count], [DIM, 1]],
            &[&s.conv, &s.q, &s.k],
            &n,
        )?;
        let gates = [&s.pair, &self.bias, &self.decay, &s.steps];
        batch.call("gdn_gates", [[1, count], [VALUES, 1]], &gates, &n)?;
        let delta = [&s.conv, &s.q, &s.k, &s.steps, &memory.state, &s.heads];
        batch.call("gdn_delta", [[DIM / 8, VALUES], [256, 1]], &delta, &n)?;
        let norm = [&s.heads, &s.packed, &self.norm, &s.out];
        batch.call("gdn_norm", [[VALUES, count], [DIM, 1]], &norm, &n)?;
        let width = VALUES * DIM;
        self.out.apply(
            batch,
            &step(&s.out, &s.branch, count, [width, WIDTH]),
            WIDTH,
        )
    }
}
