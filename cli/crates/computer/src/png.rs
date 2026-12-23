mod deflate;

use crate::port::Picture;

const SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];
const POLYNOMIAL: u32 = 0xedb8_8320;
const MODULUS: u32 = 65_521;

fn crc(bytes: &[u8]) -> u32 {
    let table: [u32; 256] = std::array::from_fn(|at| {
        (0..8).fold(at as u32, |value, _| match value & 1 {
            1 => (value >> 1) ^ POLYNOMIAL,
            _ => value >> 1,
        })
    });
    !bytes.iter().fold(u32::MAX, |crc, byte| {
        table[((crc ^ u32::from(*byte)) & 0xff) as usize] ^ (crc >> 8)
    })
}

fn adler(bytes: &[u8]) -> u32 {
    let (mut low, mut high) = (1u32, 0u32);
    for piece in bytes.chunks(5_000) {
        for byte in piece {
            low += u32::from(*byte);
            high += low;
        }
        low %= MODULUS;
        high %= MODULUS;
    }
    (high << 16) | low
}

fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    let start = out.len();
    out.extend_from_slice(kind);
    out.extend_from_slice(data);
    let check = crc(&out[start..]);
    out.extend_from_slice(&check.to_be_bytes());
}

fn above(picture: &Picture) -> Vec<u8> {
    let row = picture.width as usize * 3;
    let mut filtered = Vec::with_capacity((row + 1) * picture.height as usize);
    let mut last: &[u8] = &[];
    for line in picture.rgb.chunks_exact(row.max(1)) {
        filtered.push(2);
        let up = last.iter().copied().chain(std::iter::repeat(0));
        filtered.extend(line.iter().zip(up).map(|(byte, up)| byte.wrapping_sub(up)));
        last = line;
    }
    filtered
}

pub fn png(picture: &Picture) -> Vec<u8> {
    let filtered = above(picture);
    let mut packed = vec![0x78, 0x01];
    packed.extend(deflate::deflate(&filtered));
    packed.extend_from_slice(&adler(&filtered).to_be_bytes());
    let mut header = Vec::with_capacity(13);
    header.extend_from_slice(&picture.width.to_be_bytes());
    header.extend_from_slice(&picture.height.to_be_bytes());
    header.extend_from_slice(&[8, 2, 0, 0, 0]);
    let mut out = SIGNATURE.to_vec();
    chunk(&mut out, b"IHDR", &header);
    chunk(&mut out, b"IDAT", &packed);
    chunk(&mut out, b"IEND", &[]);
    out
}

#[cfg(test)]
mod tests;
