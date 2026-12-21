pub fn widen(bytes: &[u8]) -> Vec<f32> {
    bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| f32::from_bits(u32::from(u16::from_le_bytes(*pair)) << 16))
        .collect()
}

fn narrow(value: f32) -> u16 {
    let bits = value.to_bits();
    (bits.wrapping_add(0x7FFF + ((bits >> 16) & 1)) >> 16) as u16
}

pub fn group(w: &[f32]) -> ([u8; 4], [u8; 32]) {
    let minimum = w.iter().copied().fold(f32::INFINITY, f32::min);
    let maximum = w.iter().copied().fold(f32::NEG_INFINITY, f32::max).max(0.0);
    let low_edge = minimum.abs() > maximum.abs();
    let mut step = ((maximum - minimum) / 15.0).max(1e-7);
    if !low_edge {
        step = -step;
    }
    let edge = if low_edge { minimum } else { maximum };
    let first = (edge / step).round();
    let mut offset = 0.0;
    if first != 0.0 {
        step = edge / first;
        offset = edge;
    }
    let code = |value: f32| ((value - offset) / step).round().clamp(0.0, 15.0) as u8;
    let mut codes = [0; 32];
    for (index, pair) in w.as_chunks::<2>().0.iter().enumerate() {
        if let Some(slot) = codes.get_mut(index) {
            *slot = code(pair[0]) | (code(pair[1]) << 4);
        }
    }
    let [a, b] = narrow(step).to_le_bytes();
    let [c, d] = narrow(offset).to_le_bytes();
    ([a, b, c, d], codes)
}

pub fn row(values: &[f32], out: &mut Vec<u8>) {
    let groups = values.len() / 64;
    let start = out.len();
    out.resize(start + groups * 4, 0);
    for (index, chunk) in values.as_chunks::<64>().0.iter().enumerate() {
        let (meta, codes) = group(chunk);
        out[start + index * 4..start + index * 4 + 4].copy_from_slice(&meta);
        out.extend_from_slice(&codes);
    }
}

pub fn rows(bytes: &[u8], columns: usize) -> Vec<u8> {
    let rows = bytes.len() / (columns * 2);
    let row_bytes = columns / 16 + columns / 2;
    let lanes = std::thread::available_parallelism()
        .map_or(4, |count| count.get())
        .min(16);
    let per = rows.div_ceil(lanes).max(1);
    let parts: Vec<Vec<u8>> = std::thread::scope(|scope| {
        let handles: Vec<_> = bytes
            .chunks(per * columns * 2)
            .map(|part| {
                scope.spawn(move || {
                    let mut out = Vec::with_capacity(part.len() / (columns * 2) * row_bytes);
                    for each in part.chunks_exact(columns * 2) {
                        row(&widen(each), &mut out);
                    }
                    out
                })
            })
            .collect();
        handles
            .into_iter()
            .map(|handle| handle.join().unwrap_or_default())
            .collect()
    });
    parts.concat()
}
