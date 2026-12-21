use crate::gpu::{Batch, Device, words};
use apple::gpu::Buffer;

pub const KEPT: usize = 32;
const SPAN: usize = 512;
const MOST_CHUNKS: usize = 1024;

pub type Ranked = Vec<(f32, u32)>;

pub struct Top {
    parts: Buffer,
    out: Buffer,
    rows: usize,
    width: usize,
}

impl Top {
    pub fn open(device: &Device, rows: usize, width: usize) -> Result<Top, String> {
        Ok(Top {
            parts: device.zeros(rows * width.div_ceil(SPAN))?,
            out: device.zeros(rows * KEPT * 2)?,
            rows,
            width,
        })
    }

    pub fn run(
        &self,
        batch: &Batch,
        logits: &Buffer,
        [rows, width, stride]: [usize; 3],
    ) -> Result<(), String> {
        let chunks = width.div_ceil(SPAN);
        if rows > self.rows || width > self.width || chunks > MOST_CHUNKS {
            return Err(format!(
                "ranking {rows} rows of {width} overflows its room; report this"
            ));
        }
        let values = words(&[width, stride, chunks]);
        let first = [[chunks.div_ceil(8), rows], [256, 1]];
        batch.call("top_first", first, &[logits, &self.parts], &values)?;
        let buffers = [logits, &self.parts, &self.out];
        batch.call("top_last", [[1, rows], [1024, 1]], &buffers, &values)
    }

    pub fn ranked(&self) -> &Buffer {
        &self.out
    }

    pub fn read(&self, rows: usize) -> Result<Vec<f32>, String> {
        self.out.read(rows * KEPT * 2)
    }

    pub fn split(raw: &[f32]) -> Vec<Ranked> {
        raw.chunks(KEPT * 2)
            .map(|row| {
                let mut ranked = pairs(row);
                ranked.sort_by(order);
                ranked
            })
            .collect()
    }
}

fn pairs(row: &[f32]) -> Ranked {
    row.chunks(2)
        .filter_map(|pair| match pair {
            [value, index] if index.to_bits() != u32::MAX => Some((*value, index.to_bits())),
            _ => None,
        })
        .collect()
}

fn order(a: &(f32, u32), b: &(f32, u32)) -> std::cmp::Ordering {
    b.0.total_cmp(&a.0).then(a.1.cmp(&b.1))
}

pub fn ranking(logits: &[f32]) -> Ranked {
    let mut ranked: Ranked = logits
        .iter()
        .enumerate()
        .map(|(index, value)| (*value, index as u32))
        .collect();
    if KEPT < ranked.len() {
        ranked.select_nth_unstable_by(KEPT - 1, order);
        ranked.truncate(KEPT);
    }
    ranked.sort_by(order);
    ranked
}

#[cfg(all(test, target_os = "macos"))]
mod tests;
