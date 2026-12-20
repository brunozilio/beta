const FOUR: [f32; 16] = [
    -127.0, -104.0, -83.0, -65.0, -49.0, -35.0, -22.0, -10.0, 1.0, 13.0, 25.0, 38.0, 53.0, 69.0,
    89.0, 113.0,
];

pub fn half(bits: u16) -> f32 {
    let sign = u32::from(bits >> 15) << 31;
    let exponent = u32::from((bits >> 10) & 31);
    let fraction = u32::from(bits & 1023);
    let value = match (exponent, fraction) {
        (0, 0) => sign,
        (0, _) => {
            let magnitude = fraction as f32 / 16_777_216.0;
            return if sign == 0 { magnitude } else { -magnitude };
        }
        (31, 0) => sign | 0x7F80_0000,
        (31, _) => sign | 0x7FC0_0000,
        _ => sign | ((exponent + 112) << 23) | (fraction << 13),
    };
    f32::from_bits(value)
}

pub fn bf(value: f32) -> f32 {
    let bits = value.to_bits();
    let rounded = bits.wrapping_add(0x7FFF + ((bits >> 16) & 1));
    f32::from_bits(rounded & 0xFFFF_0000)
}

fn half_at(bytes: &[u8], at: usize) -> f32 {
    let pair = [
        bytes.get(at).copied().unwrap_or(0),
        bytes.get(at + 1).copied().unwrap_or(0),
    ];
    half(u16::from_le_bytes(pair))
}

fn k_scale(scales: &[u8], j: usize) -> (f32, f32) {
    let at = |index: usize| u32::from(scales.get(index).copied().unwrap_or(0));
    let (sc, m) = match j < 4 {
        true => (at(j) & 63, at(j + 4) & 63),
        false => (
            (at(j + 4) & 15) | ((at(j - 4) >> 6) << 4),
            (at(j + 4) >> 4) | ((at(j) >> 6) << 4),
        ),
    };
    (sc as f32, m as f32)
}

pub fn five_k(bytes: &[u8]) -> Vec<f32> {
    let mut out = Vec::with_capacity(bytes.len() / 176 * 256);
    for block in bytes.as_chunks::<176>().0 {
        let (d, dmin) = (half_at(block, 0), half_at(block, 2));
        for j in 0..8 {
            let (sc, m) = k_scale(&block[4..16], j);
            let (scale, low) = (d * sc, dmin * m);
            for l in 0..32 {
                let code = (block[48 + 32 * (j / 2) + l] >> ((j % 2) * 4)) & 15;
                let high = ((block[16 + l] >> j) & 1) << 4;
                out.push(bf(f32::from(code | high).mul_add(scale, -low)));
            }
        }
    }
    out
}

pub fn four_nl(bytes: &[u8]) -> Vec<f32> {
    let mut out = Vec::with_capacity(bytes.len() / 18 * 32);
    for block in bytes.as_chunks::<18>().0 {
        let d = half_at(block, 0);
        let mut values = [0.0; 32];
        for j in 0..16 {
            values[j] = bf(d * FOUR[usize::from(block[2 + j] & 15)]);
            values[j + 16] = bf(d * FOUR[usize::from(block[2 + j] >> 4)]);
        }
        out.extend_from_slice(&values);
    }
    out
}

pub fn eight(bytes: &[u8]) -> Vec<f32> {
    let mut out = Vec::with_capacity(bytes.len() / 34 * 32);
    for block in bytes.as_chunks::<34>().0 {
        let d = half_at(block, 0);
        out.extend(block[2..].iter().map(|code| d * f32::from(*code as i8)));
    }
    out
}

pub fn wide(bytes: &[u8], size: usize) -> Vec<f32> {
    let chunks = bytes.chunks_exact(size);
    match size {
        4 => chunks
            .map(|four| f32::from_le_bytes([four[0], four[1], four[2], four[3]]))
            .collect(),
        _ => chunks
            .map(|two| half(u16::from_le_bytes([two[0], two[1]])))
            .collect(),
    }
}

#[cfg(test)]
mod tests;
