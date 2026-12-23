const LENGTHS: [u16; 29] = [
    3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131,
    163, 195, 227, 258,
];
const LENGTH_EXTRA: [u8; 29] = [
    0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0,
];
const DISTANCES: [u16; 30] = [
    1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537,
    2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577,
];
const DISTANCE_EXTRA: [u8; 30] = [
    0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13,
    13,
];
const WINDOW: usize = 32_768;
const LONGEST: usize = 258;
const SHORTEST: usize = 3;
const BUCKETS: usize = 1 << 15;
const END: u16 = 256;

#[derive(Default)]
struct Bits {
    out: Vec<u8>,
    held: u32,
    count: u8,
}

impl Bits {
    fn put(&mut self, value: u32, count: u8) {
        self.held |= value << self.count;
        self.count += count;
        while self.count >= 8 {
            self.out.push(self.held as u8);
            self.held >>= 8;
            self.count -= 8;
        }
    }

    fn code(&mut self, code: u32, count: u8) {
        self.put(code.reverse_bits() >> (32 - u32::from(count)), count);
    }

    fn symbol(&mut self, symbol: u16) {
        let symbol = u32::from(symbol);
        match symbol {
            0..=143 => self.code(0x30 + symbol, 8),
            144..=255 => self.code(0x190 + symbol - 144, 9),
            256..=279 => self.code(symbol - 256, 7),
            _ => self.code(0xc0 + symbol - 280, 8),
        }
    }

    fn repeat(&mut self, length: usize, distance: usize) {
        let at = LENGTHS.partition_point(|base| usize::from(*base) <= length) - 1;
        self.symbol(END + 1 + at as u16);
        self.put((length - usize::from(LENGTHS[at])) as u32, LENGTH_EXTRA[at]);
        let at = DISTANCES.partition_point(|base| usize::from(*base) <= distance) - 1;
        self.code(at as u32, 5);
        let rest = distance - usize::from(DISTANCES[at]);
        self.put(rest as u32, DISTANCE_EXTRA[at]);
    }
}

fn bucket(three: &[u8]) -> usize {
    let value = three
        .iter()
        .fold(0u32, |value, byte| (value << 8) | u32::from(*byte));
    (value.wrapping_mul(2_654_435_761) >> 17) as usize % BUCKETS
}

fn matching(data: &[u8], from: usize, at: usize) -> usize {
    let most = LONGEST.min(data.len() - at);
    (0..most)
        .take_while(|step| data[from + step] == data[at + step])
        .count()
}

pub fn deflate(data: &[u8]) -> Vec<u8> {
    let mut bits = Bits::default();
    bits.put(1, 1);
    bits.put(1, 2);
    let mut seen = vec![usize::MAX; BUCKETS];
    let mut at = 0;
    while at < data.len() {
        let mut length = 0;
        let mut from = 0;
        if at + SHORTEST <= data.len() {
            let slot = bucket(&data[at..at + SHORTEST]);
            from = seen[slot];
            seen[slot] = at;
            if from != usize::MAX && at - from <= WINDOW {
                length = matching(data, from, at);
            }
        }
        if length >= SHORTEST {
            bits.repeat(length, at - from);
            at += length;
        } else {
            bits.symbol(u16::from(data[at]));
            at += 1;
        }
    }
    bits.symbol(END);
    bits.put(0, 7);
    bits.out
}
