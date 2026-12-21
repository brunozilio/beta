use super::pack;
use crate::gguf::Gguf;
use crate::gpu::Device;
use crate::weights::{Matrix, affine, values};

const NAME: &str = "output.weight";
const PART: usize = 1024;

fn packed(gguf: &Gguf, rows: std::ops::Range<usize>, columns: usize) -> Result<Vec<u8>, String> {
    let mut out = Vec::with_capacity(rows.len() * (columns / 16 + columns / 2));
    let mut first = rows.start;
    while first < rows.end {
        let last = (first + PART).min(rows.end);
        let wide = values(gguf, NAME, first..last)?;
        for row in wide.chunks_exact(columns) {
            pack::row(row, &mut out);
        }
        first = last;
    }
    Ok(out)
}

pub fn head(gguf: &Gguf, device: &Device) -> Result<Matrix, String> {
    let piece = gguf.piece(NAME)?;
    let columns = piece.shape.first().copied().unwrap_or(0);
    let rows = piece.shape.get(1).copied().unwrap_or(0);
    if columns == 0 || !columns.is_multiple_of(64) {
        return Err("the model's output has a shape the draft cannot use".to_string());
    }
    let lanes = std::thread::available_parallelism()
        .map_or(4, |count| count.get())
        .min(16);
    let per = rows.div_ceil(lanes).max(1);
    let parts: Vec<Result<Vec<u8>, String>> = std::thread::scope(|scope| {
        let handles: Vec<_> = (0..rows)
            .step_by(per)
            .map(|first| scope.spawn(move || packed(gguf, first..(first + per).min(rows), columns)))
            .collect();
        handles
            .into_iter()
            .map(|handle| {
                handle
                    .join()
                    .unwrap_or_else(|_| Err("packing the draft's head failed".to_string()))
            })
            .collect()
    });
    let mut bytes = Vec::new();
    for part in parts {
        bytes.extend(part?);
    }
    affine(device, &bytes, columns)
}
