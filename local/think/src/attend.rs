use crate::gguf::Gguf;
use crate::gpu::{Batch, Device, words};
use crate::model::Fold;
use crate::scratch::{Scratch, WIDTH};
use crate::weights::{Matrix, ROUNDED, Step, tiled, vector};
use apple::gpu::Buffer;

const HEADS: usize = 16;
const SHARED: usize = 2;
const HEAD: usize = 256;
const TURNED: usize = 32;
const BASE: f64 = 10_000_000.0;

pub struct Attend {
    q: Matrix,
    k: Matrix,
    v: Matrix,
    q_norm: Buffer,
    k_norm: Buffer,
    angles: Buffer,
    out: Matrix,
}

pub struct Cache {
    pub codes: Buffer,
    pub scales: Buffer,
    pub capacity: usize,
}

impl Cache {
    pub fn open(device: &Device, capacity: usize) -> Result<Cache, String> {
        Ok(Cache {
            codes: device.bytes(2 * capacity * SHARED * HEAD)?,
            scales: device.zeros(2 * capacity * SHARED)?,
            capacity,
        })
    }

    pub fn settle(&self, batch: &Batch, s: &Scratch, fold: &Fold) -> Result<(), String> {
        let place = words(&[fold.first, fold.kept, self.capacity]);
        let shape = [[(SHARED * HEAD).div_ceil(256), 1], [256, 1]];
        let buffers = [&self.codes, &self.scales, &s.path];
        batch.call("attend_move", shape, &buffers, &place)
    }
}

pub fn angles() -> Vec<f32> {
    (0..TURNED)
        .map(|p| {
            let power = f64::from(p as f32 / TURNED as f32);
            1.0 / BASE.powf(power) as f32
        })
        .collect()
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

impl Attend {
    pub fn open(gguf: &Gguf, device: &Device, layer: usize) -> Result<Attend, String> {
        let name = |part: &str| format!("blk.{layer}.{part}.weight");
        Ok(Attend {
            q: tiled(gguf, device, &name("attn_q"))?,
            k: tiled(gguf, device, &name("attn_k"))?,
            v: tiled(gguf, device, &name("attn_v"))?,
            q_norm: vector(gguf, device, &name("attn_q_norm"))?,
            k_norm: vector(gguf, device, &name("attn_k_norm"))?,
            angles: device.floats(&angles())?,
            out: tiled(gguf, device, &name("attn_output"))?,
        })
    }

    pub fn run(
        &self,
        batch: &Batch,
        s: &Scratch,
        cache: &Cache,
        at: [usize; 3],
    ) -> Result<(), String> {
        let [first, count, branched] = at;
        if first + count > cache.capacity {
            return Err(format!(
                "the conversation passed {} tokens, the most this model keeps; start a new one",
                cache.capacity
            ));
        }
        let pair = HEADS * HEAD * 2;
        let kv = SHARED * HEAD;
        self.q
            .apply(batch, &step(&s.h, &s.packed, count, [WIDTH, pair]), pair)?;
        self.k
            .apply(batch, &step(&s.h, &s.k, count, [WIDTH, kv]), kv)?;
        self.v
            .apply(batch, &step(&s.h, &s.v, count, [WIDTH, kv]), kv)?;
        let place = words(&[first, cache.capacity, branched]);
        let prepare = [
            &s.packed,
            &s.k,
            &s.v,
            &self.q_norm,
            &self.k_norm,
            &self.angles,
            &s.q,
            &cache.codes,
            &cache.scales,
            &s.tree,
        ];
        let groups = [HEADS + 2 * SHARED, count];
        batch.call("attend_prepare", [groups, [HEAD, 1]], &prepare, &place)?;
        let attend = [
            &s.q,
            &cache.codes,
            &cache.scales,
            &s.packed,
            &s.out,
            &s.tree,
        ];
        batch.call("attend", [[HEADS, count], [512, 1]], &attend, &place)?;
        let width = HEADS * HEAD;
        self.out.apply(
            batch,
            &step(&s.out, &s.branch, count, [width, WIDTH]),
            WIDTH,
        )
    }
}
