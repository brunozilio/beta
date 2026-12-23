use crate::port::Picture;

const LARGEST: u32 = 16_384;

fn number(bytes: &[u8], at: usize) -> u32 {
    let found = bytes.get(at..at + 4).and_then(|each| each.try_into().ok());
    found.map_or(0, u32::from_le_bytes)
}

pub fn bmp(bytes: &[u8]) -> Result<Picture, String> {
    let unreadable = || "the system wrote a picture this program cannot read".to_string();
    if !bytes.starts_with(b"BM") {
        return Err(unreadable());
    }
    let start = number(bytes, 10) as usize;
    let width = number(bytes, 18);
    let signed = number(bytes, 22) as i32;
    let height = signed.unsigned_abs();
    let depth = number(bytes, 28) & 0xffff;
    let fits = (1..=LARGEST).contains(&width) && (1..=LARGEST).contains(&height);
    if !fits || !matches!(depth, 24 | 32) {
        return Err(unreadable());
    }
    let pixel = depth as usize / 8;
    let stride = (width as usize * pixel).div_ceil(4) * 4;
    let pixels = bytes
        .get(start..start + stride * height as usize)
        .ok_or_else(unreadable)?;
    let mut rgb = Vec::with_capacity((width * height * 3) as usize);
    for row in 0..height as usize {
        let stored = match signed > 0 {
            true => height as usize - 1 - row,
            false => row,
        };
        let line = &pixels[stored * stride..][..width as usize * pixel];
        for each in line.chunks_exact(pixel) {
            rgb.extend([each[2], each[1], each[0]]);
        }
    }
    Ok(Picture { width, height, rgb })
}

#[cfg(test)]
mod tests;
