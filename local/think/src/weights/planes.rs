use crate::gguf::{Gguf, Kind};
use crate::gpu::{Device, words};
use apple::gpu::Buffer;

pub struct Planes {
    pub data: Buffer,
    pub format: usize,
}

fn layout(kind: Kind) -> Option<(usize, [usize; 4])> {
    match kind {
        Kind::Q8 => Some((3, [32, 0, 2, 1])),
        Kind::Q4K => Some((4, [16, 0, 16, 8])),
        Kind::Q5K => Some((5, [16, 4, 16, 8])),
        Kind::Q6K => Some((6, [16, 8, 20, 8])),
        Kind::Iq4Xs => Some((8, [16, 0, 8, 8])),
        _ => None,
    }
}

pub fn planes(gguf: &Gguf, device: &Device, name: &str) -> Result<Planes, String> {
    let piece = gguf.piece(name)?;
    let columns = piece.shape.first().copied().unwrap_or(1);
    let rows = piece.shape.get(1).copied().unwrap_or(1);
    let experts = piece.shape.get(2).copied().unwrap_or(1);
    let (format, [first, second, meta, per]) = layout(piece.kind)
        .filter(|_| columns.is_multiple_of(256) && rows.is_multiple_of(64))
        .ok_or_else(|| {
            format!("{name} is stored in a form this program cannot read; download the model again")
        })?;
    let groups = columns / 32;
    let each = rows * groups * (first + second) + rows * (groups / per) * meta;
    let mut native = device.bytes(piece.bytes)?;
    gguf.read(piece, 0, &mut native.bytes()[..piece.bytes])?;
    let data = device.bytes(each * experts)?;
    let count = rows * experts;
    let values = words(&[format, rows, columns, count, piece.kind.row_bytes(columns)]);
    let batch = device.batch()?;
    let grid = [groups.div_ceil(16), count.div_ceil(16)];
    batch.call("repack", [grid, [16, 16]], &[&native, &data], &values)?;
    batch.finish()?;
    Ok(Planes { data, format })
}
