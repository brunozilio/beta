pub const LARGEST: usize = 1024 * 1024;
pub const WIDEST: u32 = 1024;

const WRONG: &str = "send a PNG, JPEG or WebP photo";

fn be16(bytes: &[u8], at: usize) -> Option<u32> {
    let pair = bytes.get(at..at + 2)?;
    Some(u32::from(pair[0]) << 8 | u32::from(pair[1]))
}

fn be32(bytes: &[u8], at: usize) -> Option<u32> {
    Some(be16(bytes, at)? << 16 | be16(bytes, at + 2)?)
}

fn le(bytes: &[u8], at: usize, count: usize) -> Option<u32> {
    let read = bytes.get(at..at + count)?;
    Some(
        read.iter()
            .rev()
            .fold(0, |sum, byte| sum << 8 | u32::from(*byte)),
    )
}

fn png(bytes: &[u8]) -> Option<(u32, u32)> {
    (bytes.get(12..16)? == b"IHDR").then_some(())?;
    Some((be32(bytes, 16)?, be32(bytes, 20)?))
}

fn framed(marker: u8) -> bool {
    matches!(marker, 0xc0..=0xcf) && !matches!(marker, 0xc4 | 0xc8 | 0xcc)
}

fn jpeg(bytes: &[u8]) -> Option<(u32, u32)> {
    let mut at = 2;
    loop {
        (*bytes.get(at)? == 0xff).then_some(())?;
        let marker = *bytes.get(at + 1)?;
        if marker == 0xff {
            at += 1;
            continue;
        }
        if matches!(marker, 0x01 | 0xd0..=0xd7) {
            at += 2;
            continue;
        }
        if framed(marker) {
            return Some((be16(bytes, at + 7)?, be16(bytes, at + 5)?));
        }
        if matches!(marker, 0xd8..=0xda) {
            return None;
        }
        at += 2 + usize::try_from(be16(bytes, at + 2)?).ok()?;
    }
}

fn webp(bytes: &[u8]) -> Option<(u32, u32)> {
    (bytes.get(12..15)? == b"VP8").then_some(())?;
    match bytes.get(15)? {
        b' ' => {
            (bytes.get(23..26)? == [0x9d, 0x01, 0x2a]).then_some(())?;
            Some((le(bytes, 26, 2)? & 0x3fff, le(bytes, 28, 2)? & 0x3fff))
        }
        b'L' => {
            (*bytes.get(20)? == 0x2f).then_some(())?;
            let bits = le(bytes, 21, 4)?;
            Some(((bits & 0x3fff) + 1, ((bits >> 14) & 0x3fff) + 1))
        }
        b'X' => Some((le(bytes, 24, 3)? + 1, le(bytes, 27, 3)? + 1)),
        _ => None,
    }
}

fn read(bytes: &[u8]) -> Option<(&'static str, Option<(u32, u32)>)> {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        return Some(("png", png(bytes)));
    }
    if bytes.starts_with(&[0xff, 0xd8, 0xff]) {
        return Some(("jpg", jpeg(bytes)));
    }
    let riff = bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP");
    riff.then(|| ("webp", webp(bytes)))
}

pub fn checked(bytes: &[u8]) -> Result<&'static str, String> {
    if bytes.len() > LARGEST {
        return Err("that photo is over 1 MB; send a smaller one".to_string());
    }
    let (kind, size) = read(bytes).ok_or(WRONG)?;
    let (wide, high) = size.ok_or("that photo cannot be read; save it again and send it")?;
    if wide == 0 || high == 0 {
        return Err("that photo cannot be read; save it again and send it".to_string());
    }
    if wide > WIDEST || high > WIDEST {
        return Err(format!(
            "that photo is {wide}×{high} pixels; send one of 1024×1024 at most"
        ));
    }
    Ok(kind)
}

pub fn media(photo: &str) -> &'static str {
    match photo.rsplit('.').next() {
        Some("png") => "image/png",
        Some("jpg") => "image/jpeg",
        Some("webp") => "image/webp",
        _ => "application/octet-stream",
    }
}

#[cfg(test)]
mod tests;
