const HEADER: usize = 44;

pub fn wave(samples: &[f32], rate: u32) -> Vec<u8> {
    let size = (samples.len() * 2) as u32;
    let mut all = Vec::with_capacity(HEADER + samples.len() * 2);
    all.extend(b"RIFF");
    all.extend((size + 36).to_le_bytes());
    all.extend(b"WAVEfmt ");
    all.extend(16u32.to_le_bytes());
    all.extend(1u16.to_le_bytes());
    all.extend(1u16.to_le_bytes());
    all.extend(rate.to_le_bytes());
    all.extend((rate * 2).to_le_bytes());
    all.extend(2u16.to_le_bytes());
    all.extend(16u16.to_le_bytes());
    all.extend(b"data");
    all.extend(size.to_le_bytes());
    for sample in samples {
        let level = (sample.clamp(-1.0, 1.0) * f32::from(i16::MAX)).round() as i16;
        all.extend(level.to_le_bytes());
    }
    all
}

#[cfg(test)]
mod tests;
