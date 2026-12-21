mod choose;
mod codes;
mod file;
mod head;
mod lookup;
mod pack;
mod run;

use crate::gpu::Device;
use crate::scratch::CHUNK;
use crate::top::Top;
use crate::weights::{Matrix, affine};
use apple::gpu::Buffer;
use codes::Book;
use file::Tensors;
use std::path::Path;

pub use choose::{Guess, vocabulary};
pub use head::head;
pub use lookup::lookup;

pub const ROWS: usize = 8;
pub const MASK: u32 = 248_077;
const WIDTH: usize = 2048;
const LAYERS: usize = 5;
const WINDOW: usize = 2048;
const SHARED: usize = 2;
const DIM: usize = 128;
const INNER: usize = 6144;
const RANK: usize = 256;
const READ: usize = 5 * WIDTH;

struct Layer {
    input_norm: Buffer,
    attend_base: Buffer,
    attend_dynamic: Matrix,
    qkv: Matrix,
    kv: Matrix,
    query_norm: Buffer,
    key_norm: Buffer,
    out: Matrix,
    post_norm: Buffer,
    mlp_base: Buffer,
    mlp_dynamic: Matrix,
    gate: Matrix,
    up: Matrix,
    down: Matrix,
    keys: Buffer,
    values: Buffer,
}

struct Rows {
    h: Buffer,
    n: Buffer,
    dynamic: Buffer,
    conv: Buffer,
    qkv: Buffer,
    q: Buffer,
    k: Buffer,
    values: Buffer,
    attended: Buffer,
    out: Buffer,
    kept: Buffer,
    gate: Buffer,
    up: Buffer,
    act: Buffer,
    last: Buffer,
    picked: Buffer,
    logits: Buffer,
    context: Buffer,
    normed: Buffer,
    kv: Buffer,
}

pub struct Draft {
    tensors: Tensors,
    before: Book,
    after: Book,
    layers: Vec<Layer>,
    fc: Matrix,
    hidden_norm: Buffer,
    norm: Buffer,
    selector: Matrix,
    inverse: Buffer,
    rows: Rows,
    top: Top,
}

fn matrix(tensors: &Tensors, device: &Device, names: &[&str]) -> Result<Matrix, String> {
    let mut bytes = Vec::new();
    let mut columns = 0;
    for name in names {
        columns = tensors.find(name)?.shape.get(1).copied().unwrap_or(0);
        bytes.extend(tensors.read(name)?);
    }
    if columns == 0 || !columns.is_multiple_of(64) {
        return Err(format!(
            "{} has a shape this draft cannot use; download it again",
            names.join(", ")
        ));
    }
    let packed = pack::rows(&bytes, columns);
    if packed.len() != bytes.len() / (columns * 2) * (columns / 16 + columns / 2) {
        return Err("packing the draft failed; load it again".to_string());
    }
    affine(device, &packed, columns)
}

fn floats(tensors: &Tensors, device: &Device, name: &str) -> Result<Buffer, String> {
    device.floats(&pack::widen(&tensors.read(name)?))
}

fn layer(tensors: &Tensors, device: &Device, index: usize) -> Result<Layer, String> {
    let name = |part: &str| format!("layers.{index}.{part}");
    let attention = |part: &str| name(&format!("self_attn.{part}.weight"));
    let ring = device.zeros(SHARED * WINDOW * DIM)?;
    Ok(Layer {
        input_norm: floats(tensors, device, &name("input_layernorm.weight"))?,
        attend_base: floats(tensors, device, &name("attention_conv.base_kernel"))?,
        attend_dynamic: matrix(
            tensors,
            device,
            &[&name("attention_conv.kernel_projection.weight")],
        )?,
        qkv: matrix(
            tensors,
            device,
            &[
                &attention("q_proj"),
                &attention("k_proj"),
                &attention("v_proj"),
            ],
        )?,
        kv: matrix(
            tensors,
            device,
            &[&attention("k_proj"), &attention("v_proj")],
        )?,
        query_norm: floats(tensors, device, &attention("q_norm"))?,
        key_norm: floats(tensors, device, &attention("k_norm"))?,
        out: matrix(tensors, device, &[&attention("o_proj")])?,
        post_norm: floats(tensors, device, &name("post_attention_layernorm.weight"))?,
        mlp_base: floats(tensors, device, &name("mlp_conv.base_kernel"))?,
        mlp_dynamic: matrix(
            tensors,
            device,
            &[&name("mlp_conv.kernel_projection.weight")],
        )?,
        gate: matrix(tensors, device, &[&name("mlp.gate_proj.weight")])?,
        up: matrix(tensors, device, &[&name("mlp.up_proj.weight")])?,
        down: matrix(tensors, device, &[&name("mlp.down_proj.weight")])?,
        keys: ring,
        values: device.zeros(SHARED * WINDOW * DIM)?,
    })
}

fn rows(device: &Device, vocabulary: usize) -> Result<Rows, String> {
    let make = |width: usize| device.zeros(ROWS * width);
    Ok(Rows {
        h: make(WIDTH)?,
        n: make(WIDTH)?,
        dynamic: make(512)?,
        conv: make(WIDTH)?,
        qkv: make(WIDTH + 2 * SHARED * DIM)?,
        q: make(WIDTH)?,
        k: make(SHARED * DIM)?,
        values: make(SHARED * DIM)?,
        attended: make(WIDTH)?,
        out: make(WIDTH)?,
        kept: make(WIDTH)?,
        gate: make(INNER)?,
        up: make(INNER)?,
        act: make(INNER)?,
        last: make(WIDTH)?,
        picked: make(RANK)?,
        logits: make(vocabulary)?,
        context: device.zeros(CHUNK * WIDTH)?,
        normed: device.zeros(CHUNK * WIDTH)?,
        kv: device.zeros(CHUNK * 2 * SHARED * DIM)?,
    })
}

fn inverse() -> Vec<f32> {
    (0..DIM / 2)
        .map(|i| 1.0 / 1e7f64.powf(f64::from(i as f32 / 64.0)) as f32)
        .collect()
}

impl Draft {
    pub fn open(path: &Path, device: &Device, vocabulary: usize) -> Result<Draft, String> {
        let tensors = Tensors::open(path)?;
        let layers = (0..LAYERS)
            .map(|index| layer(&tensors, device, index))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(Draft {
            fc: matrix(&tensors, device, &["fc.weight"])?,
            hidden_norm: floats(&tensors, device, "hidden_norm.weight")?,
            norm: floats(&tensors, device, "norm.weight")?,
            selector: matrix(
                &tensors,
                device,
                &["candidate_selector.hidden_projection.weight"],
            )?,
            inverse: device.floats(&inverse())?,
            rows: rows(device, vocabulary)?,
            top: Top::open(device, ROWS - 1, vocabulary)?,
            layers,
            tensors,
            before: Book::new("candidate_selector.predecessor_codebook"),
            after: Book::new("candidate_selector.successor_codebook"),
        })
    }

    pub fn input(&mut self, rows: &[f32]) -> Result<(), String> {
        self.rows.h.write(rows)
    }
}

#[cfg(test)]
mod tests;
