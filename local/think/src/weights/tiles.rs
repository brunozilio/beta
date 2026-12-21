use super::{Matrix, Step, TILES, matrix};
use crate::gguf::{Gguf, Kind};
use crate::gpu::{Batch, Device, words};

const FEW: usize = 2;
const FRAGMENT: usize = 16;
const MOST_SPLITS: usize = 8;
const PART: usize = 512;
const COLUMN_BUDGET: usize = 72 * 40;
const MATRIX_BUDGET: usize = 338_000;
const IN_FLIGHT: usize = 8704;
const BITS: usize = 136;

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
    let rows = piece.shape.get(1).copied().unwrap_or(1);
    if piece.kind != Kind::Q8 || !columns.is_multiple_of(32) {
        return matrix(gguf, device, name);
    }
    let mut bytes = vec![0; piece.bytes];
    gguf.read(piece, 0, &mut bytes)?;
    let padded = rows.div_ceil(ROWS) * ROWS;
    let mut data = device.bytes(padded * columns + padded * columns / 16)?;
    tiles(&bytes, rows, columns, data.bytes());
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
    })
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
    pub(super) fn tiles(&self, batch: &Batch, step: &Step, outputs: usize) -> Result<(), String> {
        let splits = match &self.room {
            Some(_) => split(self.columns, outputs, step.count),
            None => 1,
        };
        let values = words(&[
            TILES,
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
