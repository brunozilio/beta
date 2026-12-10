const BLOCKS: [(usize, usize, usize, usize, usize); 10] = [
    (7, 1, 19, 0, 0),
    (10, 1, 34, 0, 0),
    (15, 1, 55, 0, 0),
    (20, 1, 80, 0, 0),
    (26, 1, 108, 0, 0),
    (18, 2, 68, 0, 0),
    (20, 2, 78, 0, 0),
    (24, 2, 97, 0, 0),
    (30, 2, 116, 0, 0),
    (18, 2, 68, 2, 69),
];

pub const LARGEST_VERSION: usize = BLOCKS.len();

fn data_capacity(version: usize) -> usize {
    let (_, first, first_size, second, second_size) = BLOCKS[version - 1];
    first * first_size + second * second_size
}

fn count_bits(version: usize) -> usize {
    if version < 10 { 8 } else { 16 }
}

pub fn smallest_version(length: usize) -> Option<usize> {
    (1..=LARGEST_VERSION)
        .find(|&version| 4 + count_bits(version) + length * 8 <= data_capacity(version) * 8)
}

struct Bits(Vec<bool>);

impl Bits {
    fn push(&mut self, value: usize, width: usize) {
        self.0
            .extend((0..width).rev().map(|at| (value >> at) & 1 == 1));
    }
}

fn data_codewords(data: &[u8], version: usize) -> Vec<u8> {
    let capacity = data_capacity(version) * 8;
    let mut bits = Bits(Vec::new());
    bits.push(0b0100, 4);
    bits.push(data.len(), count_bits(version));
    for byte in data {
        bits.push(usize::from(*byte), 8);
    }
    let terminator = (capacity - bits.0.len()).min(4);
    bits.push(0, terminator);
    bits.push(0, (8 - bits.0.len() % 8) % 8);
    let mut bytes: Vec<u8> = bits
        .0
        .chunks(8)
        .map(|chunk| {
            chunk
                .iter()
                .fold(0u8, |acc, bit| (acc << 1) | u8::from(*bit))
        })
        .collect();
    let pads = [0xEC, 0x11].into_iter().cycle();
    let missing = data_capacity(version) - bytes.len();
    bytes.extend(pads.take(missing));
    bytes
}

fn multiply(mut a: u8, mut b: u8) -> u8 {
    let mut product = 0u8;
    while b != 0 {
        if b & 1 == 1 {
            product ^= a;
        }
        let carry = a & 0x80 != 0;
        a <<= 1;
        if carry {
            a ^= 0x1D;
        }
        b >>= 1;
    }
    product
}

fn generator(degree: usize) -> Vec<u8> {
    let mut poly = vec![0u8; degree];
    if let Some(last) = poly.last_mut() {
        *last = 1;
    }
    let mut root = 1u8;
    for _ in 0..degree {
        for at in 0..degree {
            poly[at] = multiply(poly[at], root);
            if at + 1 < degree {
                poly[at] ^= poly[at + 1];
            }
        }
        root = multiply(root, 2);
    }
    poly
}

pub fn remainder(data: &[u8], degree: usize) -> Vec<u8> {
    let divisor = generator(degree);
    let mut result = vec![0u8; degree];
    for byte in data {
        let factor = byte ^ result[0];
        result.rotate_left(1);
        if let Some(last) = result.last_mut() {
            *last = 0;
        }
        for (slot, coefficient) in result.iter_mut().zip(&divisor) {
            *slot ^= multiply(*coefficient, factor);
        }
    }
    result
}

pub fn interleaved(data: &[u8], version: usize) -> Vec<u8> {
    let (ec, first, first_size, second, second_size) = BLOCKS[version - 1];
    let codewords = data_codewords(data, version);
    let sizes =
        std::iter::repeat_n(first_size, first).chain(std::iter::repeat_n(second_size, second));
    let mut blocks = Vec::new();
    let mut start = 0;
    for size in sizes {
        let block = codewords[start..start + size].to_vec();
        start += size;
        let correction = remainder(&block, ec);
        blocks.push((block, correction));
    }
    let mut out = Vec::new();
    let longest = first_size.max(second_size);
    for at in 0..longest {
        out.extend(blocks.iter().filter_map(|(block, _)| block.get(at)));
    }
    for at in 0..ec {
        out.extend(blocks.iter().map(|(_, correction)| correction[at]));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_smallest_version_fits_the_byte_capacity_of_level_l() {
        assert_eq!(smallest_version(17), Some(1));
        assert_eq!(smallest_version(18), Some(2));
        assert_eq!(smallest_version(106), Some(5));
        assert_eq!(smallest_version(107), Some(6));
        assert_eq!(smallest_version(271), Some(10));
        assert_eq!(smallest_version(272), None);
    }

    #[test]
    fn error_correction_matches_the_worked_example_of_the_standard() {
        let data = [
            0x10, 0x20, 0x0C, 0x56, 0x61, 0x80, 0xEC, 0x11, 0xEC, 0x11, 0xEC, 0x11, 0xEC, 0x11,
            0xEC, 0x11,
        ];
        let expected = [0xA5, 0x24, 0xD4, 0xC1, 0xED, 0x36, 0xC7, 0x87, 0x2C, 0x55];
        assert_eq!(remainder(&data, 10), expected);
    }

    #[test]
    fn every_version_fills_its_codewords() {
        let totals = [26, 44, 70, 100, 134, 172, 196, 242, 292, 346];
        for (version, total) in (1..=LARGEST_VERSION).zip(totals) {
            assert_eq!(interleaved(b"beta", version).len(), total);
        }
    }
}
