use super::{AFFINE, Matrix, Step, TILES, matrix};
use crate::gguf::{Gguf, Kind};
use crate::gpu::{Batch, Device, words};
use crate::top::KEPT;
use apple::gpu::Buffer;

pub const FEW: usize = 2;
const FRAGMENT: usize = 16;
const MOST_SPLITS: usize = 8;
const PART: usize = 512;
const COLUMN_BUDGET: usize = 72 * 40;
const MATRIX_BUDGET: usize = 338_000;
const IN_FLIGHT: usize = 8704;
const BITS: usize = 136;
const EIGHT: usize = 3;

const ROWS: usize = 64;
const BLOCK: usize = 34;

fn slot(element: usize) -> usize {
    8 * ((element >> 2) & 3) + 4 * (element >> 4) + (element & 3)
}

pub fn tiles(bytes: &[u8], rows: usize, columns: usize, out: &mut [u8]) -> usize {
    let groups = columns / 32;
    let padded = rows.div_ceil(ROWS) * ROWS;
    let scales = padded * columns;
    out[..padded * columns + padded * groups * 2].fill(0);
    for (row, each) in bytes.chunks_exact(groups * BLOCK).take(rows).enumerate() {
        for (group, block) in each.as_chunks::<BLOCK>().0.iter().enumerate() {
            let place = ((row / ROWS) * groups + group) * ROWS + row % ROWS;
            for (element, code) in block[2..].iter().enumerate() {
                out[place * 32 + slot(element)] = *code;
            }
            out[scales + place * 2..scales + place * 2 + 2].copy_from_slice(&block[..2]);
        }
    }
    padded
}

pub fn tiled(gguf: &Gguf, device: &Device, name: &str) -> Result<Matrix, String> {
    let piece = gguf.piece(name)?;
    let columns = piece.shape.first().copied().unwrap_or(1);
    if piece.kind != Kind::Q8 || !columns.is_multiple_of(32) {
        return matrix(gguf, device, name);
    }
    stacked(gguf, device, &[name])
}

pub fn stacked(gguf: &Gguf, device: &Device, names: &[&str]) -> Result<Matrix, String> {
    let mut bytes = Vec::new();
    let mut shape = None;
    for name in names {
        let piece = gguf.piece(name)?;
        let columns = piece.shape.first().copied().unwrap_or(1);
        if piece.kind != Kind::Q8
            || !columns.is_multiple_of(32)
            || shape.is_some_and(|c| c != columns)
        {
            return Err(format!(
                "{} cannot be stacked; download the model again",
                names.join(", ")
            ));
        }
        shape = Some(columns);
        let at = bytes.len();
        bytes.resize(at + piece.bytes, 0);
        gguf.read(piece, 0, &mut bytes[at..])?;
    }
    let columns = shape.ok_or("no tensor was named")?;
    let rows = bytes.len() / Kind::Q8.row_bytes(columns);
    let padded = rows.div_ceil(ROWS) * ROWS;
    let mut data = device.bytes(padded * columns + padded * columns / 16)?;
    tiles(&bytes, rows, columns, data.bytes());
    made(device, data, [EIGHT, columns, rows])
}

fn made(
    device: &Device,
    data: Buffer,
    [plane, columns, rows]: [usize; 3],
) -> Result<Matrix, String> {
    let padded = rows.div_ceil(ROWS) * ROWS;
    let room = match split(columns, rows, FEW) > 1 || split(columns, rows, FRAGMENT) > 1 {
        true => Some([
            device.zeros(MOST_SPLITS * FRAGMENT * padded)?,
            device.zeros(padded / 32)?,
        ]),
        false => None,
    };
    Ok(Matrix {
        data,
        format: TILES,
        columns,
        row_bytes: padded,
        expert_bytes: 0,
        room,
        plane,
    })
}

fn nibbles(code: impl Fn(usize) -> u32, c: usize) -> u32 {
    (0..4).fold(0, |word, p| {
        let e0 = 16 * (p >> 1) + 4 * c + 2 * (p & 1);
        word | (code(e0) << (4 * p)) | (code(e0 + 1) << (16 + 4 * p))
    })
}

pub fn affine_tiles(bytes: &[u8], columns: usize, out: &mut [u8]) -> usize {
    let row_bytes = columns / 16 + columns / 2;
    let rows = bytes.len() / row_bytes;
    let padded = rows.div_ceil(ROWS) * ROWS;
    let groups = columns / 32;
    let scales = padded * groups * 16;
    out[..scales + padded * groups * 2].fill(0);
    for (row, each) in bytes.chunks_exact(row_bytes).enumerate() {
        let (meta, codes) = each.split_at(columns / 16);
        for group in 0..groups {
            let place = ((row / ROWS) * groups + group) * ROWS + row % ROWS;
            let code = |e: usize| {
                let i = group * 32 + e;
                u32::from((codes[i / 2] >> (4 * (i % 2))) & 15)
            };
            for c in 0..4 {
                let at = place * 16 + 4 * c;
                out[at..at + 4].copy_from_slice(&nibbles(code, c).to_le_bytes());
            }
            if group % 2 == 0 {
                let unit = ((row / ROWS) * (groups / 2) + group / 2) * ROWS + row % ROWS;
                let from = (group / 2) * 4;
                out[scales + unit * 4..scales + unit * 4 + 4]
                    .copy_from_slice(&meta[from..from + 4]);
            }
        }
    }
    rows
}

pub fn affine(device: &Device, bytes: &[u8], columns: usize) -> Result<Matrix, String> {
    let rows = bytes.len() / (columns / 16 + columns / 2);
    let padded = rows.div_ceil(ROWS) * ROWS;
    let mut data = device.bytes(padded * columns / 2 + padded * columns / 16)?;
    affine_tiles(bytes, columns, data.bytes());
    made(device, data, [AFFINE, columns, rows])
}

fn split(columns: usize, outputs: usize, count: usize) -> usize {
    let tiles = outputs.div_ceil(32);
    let wanted = |splits: usize| match count <= FEW {
        true => tiles * splits * BITS < COLUMN_BUDGET,
        false => tiles * IN_FLIGHT * splits < MATRIX_BUDGET,
    };
    let mut splits = 1;
    while count <= FRAGMENT
        && splits < MOST_SPLITS
        && columns / (2 * splits) >= PART
        && (columns / 32).is_multiple_of(2 * splits)
        && wanted(splits)
    {
        splits *= 2;
    }
    splits
}

impl Matrix {
    pub fn rescore(
        &self,
        batch: &Batch,
        x: &Buffer,
        ranked: &Buffer,
        [rows, first]: [usize; 2],
    ) -> Result<(), String> {
        let values = words(&[self.columns, self.row_bytes, KEPT, first]);
        let shape = [[KEPT, rows], [32, 1]];
        batch.call("rescore", shape, &[&self.data, x, ranked], &values)
    }

    pub(super) fn tiles(&self, batch: &Batch, step: &Step, outputs: usize) -> Result<(), String> {
        let splits = match &self.room {
            Some(_) => split(self.columns, outputs, step.count),
            None => 1,
        };
        let values = words(&[
            self.plane,
            self.columns,
            outputs,
            step.count,
            self.row_bytes,
            step.x_stride,
            step.y_stride,
            step.mode,
            splits,
            0,
            step.skip,
        ]);
        let [partials, counters] = match &self.room {
            Some([partials, counters]) => [partials, counters],
            None => [&self.data, &self.data],
        };
        let buffers = [&self.data, step.x, step.y, partials, counters];
        let (kernel, height) = match step.count <= FEW {
            true => ("linear_column", splits),
            false => ("linear_matrix", step.count.div_ceil(FRAGMENT) * splits),
        };
        let groups = [outputs.div_ceil(32), height];
        batch.call(kernel, [groups, [256, 1]], &buffers, &values)
    }
}

#[cfg(test)]
mod tests;
