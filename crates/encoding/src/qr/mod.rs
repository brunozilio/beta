mod codewords;
mod penalty;

use codewords::{interleaved, smallest_version};

pub struct Code {
    pub size: usize,
    dark: Vec<bool>,
}

impl Code {
    pub fn dark(&self, x: usize, y: usize) -> bool {
        x < self.size && y < self.size && self.dark[y * self.size + x]
    }
}

struct Grid {
    size: usize,
    dark: Vec<bool>,
    fixed: Vec<bool>,
}

impl Grid {
    fn set(&mut self, x: usize, y: usize, dark: bool) {
        let at = y * self.size + x;
        self.dark[at] = dark;
        self.fixed[at] = true;
    }

    fn finder(&mut self, left: usize, top: usize) {
        for dy in -1i32..=7 {
            for dx in -1i32..=7 {
                let (x, y) = (left as i32 + dx, top as i32 + dy);
                if x < 0 || y < 0 || x >= self.size as i32 || y >= self.size as i32 {
                    continue;
                }
                let ring = dx.min(dy).min(6 - dx).min(6 - dy);
                self.set(x as usize, y as usize, ring == 0 || ring >= 2);
            }
        }
    }

    fn alignment(&mut self, cx: usize, cy: usize) {
        for dy in 0..5 {
            for dx in 0..5 {
                let ring = dx.min(dy).min(4 - dx).min(4 - dy);
                self.set(cx + dx - 2, cy + dy - 2, ring != 1);
            }
        }
    }

    fn functions(&mut self, version: usize) {
        let size = self.size;
        for at in 0..size {
            self.set(6, at, at.is_multiple_of(2));
            self.set(at, 6, at.is_multiple_of(2));
        }
        self.finder(0, 0);
        self.finder(size - 7, 0);
        self.finder(0, size - 7);
        let centers = alignment_centers(version);
        let last = centers.len().saturating_sub(1);
        for (i, &cy) in centers.iter().enumerate() {
            for (j, &cx) in centers.iter().enumerate() {
                let corner = (i == 0 && j == 0) || (i == 0 && j == last) || (i == last && j == 0);
                if !corner {
                    self.alignment(cx, cy);
                }
            }
        }
        self.format(0);
        self.version(version);
    }

    fn format(&mut self, mask: usize) {
        let data = (0b01 << 3) | mask;
        let mut rem = data;
        for _ in 0..10 {
            rem = (rem << 1) ^ ((rem >> 9) * 0x537);
        }
        let bits = ((data << 10) | rem) ^ 0x5412;
        let bit = |at: usize| (bits >> at) & 1 == 1;
        let size = self.size;
        for at in 0..=5 {
            self.set(8, at, bit(at));
        }
        self.set(8, 7, bit(6));
        self.set(8, 8, bit(7));
        self.set(7, 8, bit(8));
        for at in 9..15 {
            self.set(14 - at, 8, bit(at));
        }
        for at in 0..8 {
            self.set(size - 1 - at, 8, bit(at));
        }
        for at in 8..15 {
            self.set(8, size - 15 + at, bit(at));
        }
        self.set(8, size - 8, true);
    }

    fn version(&mut self, version: usize) {
        if version < 7 {
            return;
        }
        let mut rem = version;
        for _ in 0..12 {
            rem = (rem << 1) ^ ((rem >> 11) * 0x1F25);
        }
        let bits = (version << 12) | rem;
        for at in 0..18 {
            let dark = (bits >> at) & 1 == 1;
            let (a, b) = (self.size - 11 + at % 3, at / 3);
            self.set(a, b, dark);
            self.set(b, a, dark);
        }
    }

    fn place(&mut self, codewords: &[u8]) {
        let bits = codewords
            .iter()
            .flat_map(|byte| (0..8).rev().map(move |at| (byte >> at) & 1 == 1));
        let free: Vec<usize> = zigzag(self.size)
            .into_iter()
            .filter(|at| !self.fixed[*at])
            .collect();
        for (at, dark) in free.into_iter().zip(bits) {
            self.dark[at] = dark;
        }
    }

    fn masked(&self, mask: usize, fixed: &[bool]) -> Grid {
        let mut grid = Grid {
            size: self.size,
            dark: self.dark.clone(),
            fixed: fixed.to_vec(),
        };
        for y in 0..self.size {
            for x in 0..self.size {
                let at = y * self.size + x;
                if !fixed[at] && flips(mask, x, y) {
                    grid.dark[at] = !grid.dark[at];
                }
            }
        }
        grid.format(mask);
        grid
    }
}

fn zigzag(size: usize) -> Vec<usize> {
    let mut order = Vec::with_capacity(size * size);
    let mut right = size as i32 - 1;
    while right >= 1 {
        if right == 6 {
            right = 5;
        }
        let upward = (right + 1) & 2 == 0;
        for vertical in 0..size {
            let y = if upward {
                size - 1 - vertical
            } else {
                vertical
            };
            order.push(y * size + right as usize);
            order.push(y * size + right as usize - 1);
        }
        right -= 2;
    }
    order
}

fn flips(mask: usize, x: usize, y: usize) -> bool {
    match mask {
        0 => (x + y).is_multiple_of(2),
        1 => y.is_multiple_of(2),
        2 => x.is_multiple_of(3),
        3 => (x + y).is_multiple_of(3),
        4 => (x / 3 + y / 2).is_multiple_of(2),
        5 => x * y % 2 + x * y % 3 == 0,
        6 => (x * y % 2 + x * y % 3).is_multiple_of(2),
        _ => ((x + y) % 2 + x * y % 3).is_multiple_of(2),
    }
}

fn alignment_centers(version: usize) -> Vec<usize> {
    match version {
        1 => vec![],
        2..=6 => vec![6, 4 * version + 10],
        _ => {
            let last = 4 * version + 10;
            let middle = (6 + last) / 2;
            let middle = middle + middle % 2;
            vec![6, middle, last]
        }
    }
}

pub fn encode(data: &[u8]) -> Result<Code, String> {
    let Some(version) = smallest_version(data.len()) else {
        return Err(format!(
            "{} bytes do not fit a QR code here; keep it under 272 bytes",
            data.len()
        ));
    };
    let size = 17 + 4 * version;
    let mut grid = Grid {
        size,
        dark: vec![false; size * size],
        fixed: vec![false; size * size],
    };
    grid.functions(version);
    let fixed = grid.fixed.clone();
    grid.place(&interleaved(data, version));
    let best = (0..8)
        .map(|mask| grid.masked(mask, &fixed))
        .min_by_key(|candidate| penalty::score(size, &candidate.dark));
    let dark = best.map(|grid| grid.dark).unwrap_or(grid.dark);
    Ok(Code { size, dark })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn alignment_centers_follow_the_standard_table() {
        assert_eq!(alignment_centers(2), vec![6, 18]);
        assert_eq!(alignment_centers(6), vec![6, 34]);
        assert_eq!(alignment_centers(7), vec![6, 22, 38]);
        assert_eq!(alignment_centers(8), vec![6, 24, 42]);
        assert_eq!(alignment_centers(9), vec![6, 26, 46]);
        assert_eq!(alignment_centers(10), vec![6, 28, 50]);
    }

    #[test]
    fn a_short_text_makes_a_version_one_code_with_its_finders() {
        let code = encode(b"beta").unwrap();
        assert_eq!(code.size, 21);
        for (x, y) in [(0, 0), (6, 0), (0, 6), (20, 0), (0, 20), (2, 2)] {
            assert!(code.dark(x, y), "({x},{y}) should be dark");
        }
        assert!(!code.dark(1, 1));
        assert!(!code.dark(7, 7));
        assert!(code.dark(8, 13));
    }

    #[test]
    fn a_long_link_grows_the_version_and_too_long_is_refused() {
        let link = "x".repeat(150);
        assert_eq!(encode(link.as_bytes()).unwrap().size, 17 + 4 * 7);
        assert!(encode(&[b'x'; 300]).is_err());
    }
}
