use crate::gguf::{Gguf, Kind, Piece};
use crate::gpu::{Batch, Device, words};
use crate::numbers::{eight, wide};
use apple::gpu::Buffer;

mod tiles;
pub use tiles::tiled;

pub const ROUNDED: usize = 0;
pub const RAW: usize = 1;
pub const SQUEEZED: usize = 2;
const PLANAR: usize = 9;
const AFFINE: usize = 10;
const TILES: usize = 11;
const TILED: usize = 64;

pub struct Matrix {
    pub data: Buffer,
    format: usize,
    pub columns: usize,
    row_bytes: usize,
    expert_bytes: usize,
    room: Option<[Buffer; 2]>,
}

pub struct Step<'a> {
    pub x: &'a Buffer,
    pub y: &'a Buffer,
    pub count: usize,
    pub x_stride: usize,
    pub y_stride: usize,
    pub mode: usize,
    pub skip: usize,
}

fn format(kind: Kind) -> usize {
    match kind {
        Kind::F32 => 0,
        Kind::F16 => 1,
        Kind::Bf16 => 2,
        Kind::Q8 => 3,
        Kind::Q4K => 4,
        Kind::Q5K => 5,
        Kind::Q6K => 6,
        Kind::Iq4Nl => 7,
        Kind::Iq4Xs => 8,
    }
}

fn planar(bytes: &mut [u8], columns: usize) {
    let blocks = columns / 32;
    let mut row = vec![0; blocks * 34];
    for each in bytes.chunks_exact_mut(blocks * 34) {
        for (index, block) in each.as_chunks::<34>().0.iter().enumerate() {
            row[2 * index..2 * index + 2].copy_from_slice(&block[..2]);
            let codes = 2 * blocks + 32 * index;
            row[codes..codes + 32].copy_from_slice(&block[2..]);
        }
        each.copy_from_slice(&row);
    }
}

pub fn matrix(gguf: &Gguf, device: &Device, name: &str) -> Result<Matrix, String> {
    joined(gguf, device, &[name])
}

pub fn joined(gguf: &Gguf, device: &Device, names: &[&str]) -> Result<Matrix, String> {
    let pieces: Vec<&Piece> = names
        .iter()
        .map(|name| gguf.piece(name))
        .collect::<Result<_, _>>()?;
    let first = pieces.first().ok_or("no tensor was named")?;
    let kind = first.kind;
    let columns = first.shape.first().copied().unwrap_or(1);
    let row_bytes = kind.row_bytes(columns);
    let total: usize = pieces.iter().map(|piece| piece.bytes).sum();
    if pieces
        .iter()
        .any(|piece| piece.kind != kind || piece.shape.first() != Some(&columns))
    {
        return Err(format!(
            "{} cannot be joined; download the model again",
            names.join(", ")
        ));
    }
    let mut data = device.bytes(total)?;
    let mut at = 0;
    for piece in &pieces {
        gguf.read(piece, 0, &mut data.bytes()[at..at + piece.bytes])?;
        at += piece.bytes;
    }
    let mut format = format(kind);
    if kind == Kind::Q8 && columns % 256 == 0 {
        planar(&mut data.bytes()[..total], columns);
        format = PLANAR;
    }
    let per = first.shape.get(1).copied().unwrap_or(1);
    Ok(Matrix {
        data,
        format,
        columns,
        row_bytes,
        expert_bytes: row_bytes * per,
        room: None,
    })
}

pub fn values(gguf: &Gguf, name: &str, rows: std::ops::Range<usize>) -> Result<Vec<f32>, String> {
    let piece = gguf.piece(name)?;
    let columns = piece.shape.first().copied().unwrap_or(1);
    let row_bytes = piece.kind.row_bytes(columns);
    let mut bytes = vec![0; row_bytes * rows.len()];
    gguf.read(piece, row_bytes * rows.start, &mut bytes)?;
    match piece.kind {
        Kind::F32 => Ok(wide(&bytes, 4)),
        Kind::F16 => Ok(wide(&bytes, 2)),
        Kind::Q8 => Ok(eight(&bytes)),
        _ => Err(format!("{name} is stored in a form read only on the GPU")),
    }
}

pub fn vector(gguf: &Gguf, device: &Device, name: &str) -> Result<Buffer, String> {
    let piece = gguf.piece(name)?;
    let rows = piece.shape.iter().skip(1).product::<usize>().max(1);
    device.floats(&values(gguf, name, 0..rows)?)
}

pub fn affine(device: &Device, bytes: &[u8], columns: usize) -> Result<Matrix, String> {
    let row_bytes = columns / 16 + columns / 2;
    let mut data = device.bytes(bytes.len())?;
    data.bytes()[..bytes.len()].copy_from_slice(bytes);
    Ok(Matrix {
        data,
        format: AFFINE,
        columns,
        row_bytes,
        expert_bytes: bytes.len(),
        room: None,
    })
}

impl Matrix {
    pub fn expert_bytes(&self) -> usize {
        self.expert_bytes
    }

    pub fn layout(&self) -> [usize; 2] {
        [self.format, self.row_bytes]
    }

    fn shape(&self, step: &Step, outputs: usize, per_row: usize) -> Vec<u32> {
        words(&[
            self.format,
            self.columns,
            outputs,
            step.count,
            self.row_bytes,
            step.x_stride,
            step.y_stride,
            step.mode,
            self.expert_bytes,
            per_row,
            step.skip,
        ])
    }

    pub fn apply(&self, batch: &Batch, step: &Step, outputs: usize) -> Result<(), String> {
        if self.format == TILES {
            return self.tiles(batch, step, outputs);
        }
        if step.count >= TILED {
            let groups = [outputs.div_ceil(64), step.count.div_ceil(32)];
            let values = self.shape(step, outputs, 0);
            return batch.call(
                "gemm",
                [groups, [128, 1]],
                &[&self.data, step.x, step.y],
                &values,
            );
        }
        let groups = [outputs.div_ceil(8), step.count.div_ceil(8)];
        let values = self.shape(step, outputs, 0);
        batch.call(
            "linear",
            [groups, [256, 1]],
            &[&self.data, step.x, step.y],
            &values,
        )
    }
}
