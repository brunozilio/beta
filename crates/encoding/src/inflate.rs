const LENGTH_BASE: [u16; 29] = [
    3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131,
    163, 195, 227, 258,
];
const LENGTH_EXTRA: [u8; 29] = [
    0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0,
];
const DIST_BASE: [u16; 30] = [
    1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537,
    2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577,
];
const DIST_EXTRA: [u8; 30] = [
    0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13,
    13,
];
const ORDER: [usize; 19] = [
    16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15,
];
const BROKEN: &str = "the compressed data is broken";

struct Bits<'a> {
    data: &'a [u8],
    pos: usize,
    held: u64,
    count: u32,
}

impl Bits<'_> {
    fn need(&mut self, n: u32) -> Result<(), String> {
        while self.count < n {
            let byte = *self.data.get(self.pos).ok_or(BROKEN)?;
            self.held |= (byte as u64) << self.count;
            self.pos += 1;
            self.count += 8;
        }
        Ok(())
    }

    fn take(&mut self, n: u32) -> Result<u32, String> {
        if n == 0 {
            return Ok(0);
        }
        self.need(n)?;
        let value = (self.held & ((1u64 << n) - 1)) as u32;
        self.held >>= n;
        self.count -= n;
        Ok(value)
    }

    fn align(&mut self) {
        let drop = self.count % 8;
        self.held >>= drop;
        self.count -= drop;
    }
}

struct Huffman {
    counts: [u16; 16],
    symbols: Vec<u16>,
}

impl Huffman {
    fn new(lengths: &[u8]) -> Huffman {
        let mut counts = [0u16; 16];
        for &l in lengths {
            counts[l as usize] += 1;
        }
        counts[0] = 0;
        let mut offsets = [0u16; 16];
        for i in 1..15 {
            offsets[i + 1] = offsets[i] + counts[i];
        }
        let mut symbols = vec![0u16; lengths.len()];
        for (symbol, &l) in lengths.iter().enumerate() {
            if l != 0 {
                symbols[offsets[l as usize] as usize] = symbol as u16;
                offsets[l as usize] += 1;
            }
        }
        Huffman { counts, symbols }
    }

    fn decode(&self, bits: &mut Bits) -> Result<u16, String> {
        let (mut code, mut first, mut index) = (0i32, 0i32, 0i32);
        for len in 1..16 {
            code |= bits.take(1)? as i32;
            let count = self.counts[len] as i32;
            if code - count < first {
                return self
                    .symbols
                    .get((index + code - first) as usize)
                    .copied()
                    .ok_or_else(|| BROKEN.to_string());
            }
            index += count;
            first = (first + count) << 1;
            code <<= 1;
        }
        Err(BROKEN.to_string())
    }
}

pub fn zlib(data: &[u8]) -> Result<Vec<u8>, String> {
    let body = data.get(2..).ok_or(BROKEN)?;
    inflate(body)
}

pub fn inflate(data: &[u8]) -> Result<Vec<u8>, String> {
    let mut bits = Bits {
        data,
        pos: 0,
        held: 0,
        count: 0,
    };
    let mut out = Vec::with_capacity(data.len() * 4);
    loop {
        let last = bits.take(1)?;
        match bits.take(2)? {
            0 => stored(&mut bits, &mut out)?,
            1 => block(&mut bits, &mut out, &fixed())?,
            2 => {
                let tables = dynamic(&mut bits)?;
                block(&mut bits, &mut out, &tables)?
            }
            _ => return Err(BROKEN.to_string()),
        }
        if last == 1 {
            return Ok(out);
        }
    }
}

fn stored(bits: &mut Bits, out: &mut Vec<u8>) -> Result<(), String> {
    bits.align();
    let len = bits.take(16)? as usize;
    bits.take(16)?;
    for _ in 0..len {
        out.push(bits.take(8)? as u8);
    }
    Ok(())
}

fn fixed() -> (Huffman, Huffman) {
    let mut lengths = [8u8; 288];
    lengths[144..256].fill(9);
    lengths[256..280].fill(7);
    (Huffman::new(&lengths), Huffman::new(&[5u8; 30]))
}

fn dynamic(bits: &mut Bits) -> Result<(Huffman, Huffman), String> {
    let literals = bits.take(5)? as usize + 257;
    let distances = bits.take(5)? as usize + 1;
    let codes = bits.take(4)? as usize + 4;
    let mut code_lengths = [0u8; 19];
    for &slot in ORDER.iter().take(codes) {
        code_lengths[slot] = bits.take(3)? as u8;
    }
    let lengths_code = Huffman::new(&code_lengths);
    let mut lengths = Vec::with_capacity(literals + distances);
    while lengths.len() < literals + distances {
        let symbol = lengths_code.decode(bits)?;
        let (value, repeat) = match symbol {
            0..=15 => (symbol as u8, 1),
            16 => (*lengths.last().ok_or(BROKEN)?, 3 + bits.take(2)?),
            17 => (0, 3 + bits.take(3)?),
            _ => (0, 11 + bits.take(7)?),
        };
        lengths.extend(std::iter::repeat_n(value, repeat as usize));
    }
    if lengths.len() > literals + distances {
        return Err(BROKEN.to_string());
    }
    let (lit, dist) = lengths.split_at(literals);
    Ok((Huffman::new(lit), Huffman::new(dist)))
}

fn block(bits: &mut Bits, out: &mut Vec<u8>, tables: &(Huffman, Huffman)) -> Result<(), String> {
    loop {
        let symbol = tables.0.decode(bits)? as usize;
        if symbol < 256 {
            out.push(symbol as u8);
            continue;
        }
        if symbol == 256 {
            return Ok(());
        }
        let at = symbol - 257;
        let base = *LENGTH_BASE.get(at).ok_or(BROKEN)? as usize;
        let len = base + bits.take(LENGTH_EXTRA[at] as u32)? as usize;
        let code = tables.1.decode(bits)? as usize;
        let start = *DIST_BASE.get(code).ok_or(BROKEN)? as usize;
        let dist = start + bits.take(DIST_EXTRA[code] as u32)? as usize;
        let from = out.len().checked_sub(dist).ok_or(BROKEN)?;
        for i in 0..len {
            out.push(out[from + i]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{inflate, zlib};

    #[test]
    fn reads_stored_fixed_and_dynamic_blocks() {
        assert_eq!(
            inflate(&[1, 3, 0, 252, 255, b'a', b'b', b'c']).unwrap(),
            b"abc"
        );
        assert_eq!(
            zlib(&[
                0x78, 0x9c, 0xcb, 0x48, 0xcd, 0xc9, 0xc9, 0x07, 0x00, 0x06, 0x2c, 0x02, 0x15
            ])
            .unwrap(),
            b"hello"
        );
        let dynamic = [
            0x78, 0xda, 0xed, 0x8c, 0xc9, 0x11, 0x80, 0x20, 0x0c, 0x45, 0x5b, 0xf9, 0x15, 0xd8,
            0x80, 0xd5, 0x80, 0xa2, 0x44, 0x85, 0x20, 0xb2, 0x08, 0xd5, 0x9b, 0xb1, 0x0b, 0x67,
            0x3c, 0xbf, 0x25, 0x59, 0x83, 0x33, 0xd3, 0xb4, 0x43, 0x47, 0xae, 0x1e, 0x0b, 0xdf,
            0xd8, 0xb2, 0x0b, 0x17, 0xb8, 0x98, 0x88, 0x24, 0xf8, 0x50, 0xbd, 0x61, 0xe6, 0x75,
            0x44, 0x50, 0xe2, 0xb9, 0x06, 0x2d, 0x52, 0xa5, 0x64, 0xb1, 0x50, 0x31, 0x82, 0xba,
            0xf1, 0x38, 0xe8, 0xcc, 0x1c, 0xa5, 0x5d, 0xaf, 0xe1, 0xcd, 0xfe, 0xeb, 0x57, 0xae,
            0x0f, 0x35, 0x73, 0xbb, 0x03,
        ];
        let text = zlib(&dynamic).unwrap();
        let line = "the quick brown fox jumps over the lazy dog; pack my box with five dozen liquor jugs. ";
        assert_eq!(String::from_utf8(text).unwrap(), line.repeat(6));
    }
}
