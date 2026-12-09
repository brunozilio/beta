use crate::image::Image;

const ZIGZAG: [usize; 64] = [
    0, 1, 8, 16, 9, 2, 3, 10, 17, 24, 32, 25, 18, 11, 4, 5, 12, 19, 26, 33, 40, 48, 41, 34, 27, 20,
    13, 6, 7, 14, 21, 28, 35, 42, 49, 56, 57, 50, 43, 36, 29, 22, 15, 23, 30, 37, 44, 51, 58, 59,
    52, 45, 38, 31, 39, 46, 53, 60, 61, 54, 47, 55, 62, 63,
];
const BROKEN: &str = "the JPEG data is broken";

pub fn is_jpeg(data: &[u8]) -> bool {
    data.starts_with(&[0xFF, 0xD8])
}

#[derive(Clone, Default)]
struct Huffman {
    max: [i32; 18],
    offset: [i32; 17],
    values: Vec<u8>,
}

struct Component {
    id: u8,
    h: usize,
    v: usize,
    table: usize,
    blocks_w: usize,
    blocks_h: usize,
    coefs: Vec<i32>,
    pred: i32,
    dc: usize,
    ac: usize,
}

struct Scan {
    members: Vec<usize>,
    start: usize,
    end: usize,
    high: u32,
    low: u32,
}

struct Decoder<'a> {
    data: &'a [u8],
    pos: usize,
    held: u32,
    count: u32,
    quant: [[i32; 64]; 4],
    dc: [Huffman; 4],
    ac: [Huffman; 4],
    parts: Vec<Component>,
    width: usize,
    height: usize,
    hmax: usize,
    vmax: usize,
    restart: usize,
    eobrun: u32,
    progressive: bool,
    rgb: bool,
}

pub fn decode(data: &[u8]) -> Result<Image, String> {
    if !is_jpeg(data) {
        return Err("not a JPEG file".into());
    }
    let mut d = Decoder {
        data,
        pos: 2,
        held: 0,
        count: 0,
        quant: [[0; 64]; 4],
        dc: Default::default(),
        ac: Default::default(),
        parts: Vec::new(),
        width: 0,
        height: 0,
        hmax: 1,
        vmax: 1,
        restart: 0,
        eobrun: 0,
        progressive: false,
        rgb: false,
    };
    d.markers()?;
    d.image()
}

impl Decoder<'_> {
    fn byte(&mut self) -> Result<u8, String> {
        let b = *self.data.get(self.pos).ok_or(BROKEN)?;
        self.pos += 1;
        Ok(b)
    }

    fn word(&mut self) -> Result<usize, String> {
        Ok(((self.byte()? as usize) << 8) | self.byte()? as usize)
    }

    fn markers(&mut self) -> Result<(), String> {
        loop {
            while self.byte()? != 0xFF {}
            let mut marker = self.byte()?;
            while marker == 0xFF {
                marker = self.byte()?;
            }
            match marker {
                0xD9 => return Ok(()),
                0xD0..=0xD7 | 0x00 | 0x01 => {}
                0xC0..=0xC2 => self.frame(marker == 0xC2)?,
                0xC3 | 0xC5..=0xC7 | 0xC9..=0xCB | 0xCD..=0xCF => {
                    return Err("this JPEG coding (lossless or arithmetic) is not supported".into());
                }
                0xC4 => self.huffman()?,
                0xDB => self.tables()?,
                0xDD => {
                    self.word()?;
                    self.restart = self.word()?;
                }
                0xDA => self.scan()?,
                0xEE => self.adobe()?,
                _ => {
                    let len = self.word()?;
                    self.pos += len.saturating_sub(2);
                }
            }
        }
    }

    fn adobe(&mut self) -> Result<(), String> {
        let len = self.word()?;
        let body = self.data.get(self.pos..self.pos + len - 2).ok_or(BROKEN)?;
        if body.starts_with(b"Adobe") && body.len() >= 12 {
            self.rgb = body[11] == 0;
        }
        self.pos += len - 2;
        Ok(())
    }

    fn tables(&mut self) -> Result<(), String> {
        let end = self.pos + self.word()?;
        while self.pos + 1 < end {
            let info = self.byte()?;
            let wide = info >> 4 == 1;
            let table = (info & 3) as usize;
            for &slot in &ZIGZAG {
                self.quant[table][slot] = if wide {
                    self.word()? as i32
                } else {
                    self.byte()? as i32
                };
            }
        }
        Ok(())
    }

    fn huffman(&mut self) -> Result<(), String> {
        let end = self.pos + self.word()?;
        while self.pos + 1 < end {
            let info = self.byte()?;
            let mut counts = [0usize; 17];
            for count in counts.iter_mut().skip(1) {
                *count = self.byte()? as usize;
            }
            let total: usize = counts.iter().sum();
            let values = self
                .data
                .get(self.pos..self.pos + total)
                .ok_or(BROKEN)?
                .to_vec();
            self.pos += total;
            let table = build(&counts, values);
            match info >> 4 {
                0 => self.dc[(info & 3) as usize] = table,
                _ => self.ac[(info & 3) as usize] = table,
            }
        }
        Ok(())
    }

    fn frame(&mut self, progressive: bool) -> Result<(), String> {
        self.progressive = progressive;
        self.word()?;
        if self.byte()? != 8 {
            return Err("only 8-bit JPEG is supported".into());
        }
        self.height = self.word()?;
        self.width = self.word()?;
        let count = self.byte()? as usize;
        if count != 1 && count != 3 {
            return Err(format!("JPEG with {count} channels is not supported"));
        }
        for _ in 0..count {
            let id = self.byte()?;
            let sampling = self.byte()?;
            let table = (self.byte()? & 3) as usize;
            let (h, v) = (
                ((sampling >> 4) as usize).max(1),
                ((sampling & 15) as usize).max(1),
            );
            self.parts.push(Component {
                id,
                h,
                v,
                table,
                blocks_w: 0,
                blocks_h: 0,
                coefs: Vec::new(),
                pred: 0,
                dc: 0,
                ac: 0,
            });
        }
        self.hmax = self.parts.iter().map(|c| c.h).max().unwrap_or(1);
        self.vmax = self.parts.iter().map(|c| c.v).max().unwrap_or(1);
        let (mx, my) = (
            self.width.div_ceil(8 * self.hmax),
            self.height.div_ceil(8 * self.vmax),
        );
        for c in &mut self.parts {
            c.blocks_w = mx * c.h;
            c.blocks_h = my * c.v;
            c.coefs = vec![0; c.blocks_w * c.blocks_h * 64];
        }
        Ok(())
    }

    fn scan(&mut self) -> Result<(), String> {
        self.word()?;
        let count = self.byte()? as usize;
        let mut members = Vec::new();
        for _ in 0..count {
            let id = self.byte()?;
            let tables = self.byte()?;
            let index = self.parts.iter().position(|c| c.id == id).ok_or(BROKEN)?;
            self.parts[index].dc = (tables >> 4) as usize & 3;
            self.parts[index].ac = (tables & 15) as usize & 3;
            members.push(index);
        }
        let start = self.byte()? as usize;
        let end = self.byte()? as usize;
        let approx = self.byte()?;
        let scan = Scan {
            members,
            start,
            end: end.min(63),
            high: (approx >> 4) as u32,
            low: (approx & 15) as u32,
        };
        if !self.progressive {
            return self.entropy(&Scan {
                start: 0,
                end: 63,
                high: 0,
                low: 0,
                ..scan
            });
        }
        self.entropy(&scan)
    }

    fn entropy(&mut self, scan: &Scan) -> Result<(), String> {
        self.reset();
        let single = scan.members.len() == 1;
        let units: Vec<(usize, usize)> = match single {
            true => {
                let c = &self.parts[scan.members[0]];
                let w = (self.width * c.h).div_ceil(self.hmax).div_ceil(8);
                let h = (self.height * c.v).div_ceil(self.vmax).div_ceil(8);
                (0..h).flat_map(|y| (0..w).map(move |x| (x, y))).collect()
            }
            false => {
                let (mx, my) = (
                    self.width.div_ceil(8 * self.hmax),
                    self.height.div_ceil(8 * self.vmax),
                );
                (0..my).flat_map(|y| (0..mx).map(move |x| (x, y))).collect()
            }
        };
        for (n, &(ux, uy)) in units.iter().enumerate() {
            if self.restart > 0 && n > 0 && n % self.restart == 0 {
                self.restart_marker();
            }
            for &m in &scan.members {
                let (h, v) = if single {
                    (1, 1)
                } else {
                    (self.parts[m].h, self.parts[m].v)
                };
                for by in 0..v {
                    for bx in 0..h {
                        let block = (uy * v + by) * self.parts[m].blocks_w + ux * h + bx;
                        self.block(m, block, scan)?;
                    }
                }
            }
        }
        self.skip_to_marker();
        Ok(())
    }

    fn reset(&mut self) {
        self.held = 0;
        self.count = 0;
        self.eobrun = 0;
        for c in &mut self.parts {
            c.pred = 0;
        }
    }

    fn restart_marker(&mut self) {
        self.skip_to_marker();
        if self.pos + 1 < self.data.len() && (0xD0..=0xD7).contains(&self.data[self.pos + 1]) {
            self.pos += 2;
        }
        self.reset();
    }

    fn skip_to_marker(&mut self) {
        while self.pos + 1 < self.data.len() {
            let next = self.data[self.pos + 1];
            if self.data[self.pos] == 0xFF && next != 0 && next != 0xFF {
                return;
            }
            self.pos += 1;
        }
    }

    fn bit(&mut self) -> u32 {
        if self.count == 0 {
            let b = match self.data.get(self.pos) {
                Some(&0xFF) if self.data.get(self.pos + 1) == Some(&0) => {
                    self.pos += 2;
                    0xFF
                }
                Some(&0xFF) | None => 0,
                Some(&b) => {
                    self.pos += 1;
                    b
                }
            };
            self.held = b as u32;
            self.count = 8;
        }
        self.count -= 1;
        (self.held >> self.count) & 1
    }

    fn bits(&mut self, n: u32) -> i32 {
        (0..n).fold(0, |acc, _| (acc << 1) | self.bit() as i32)
    }

    fn receive(&mut self, n: u32) -> i32 {
        let v = self.bits(n);
        if n > 0 && v < 1 << (n - 1) {
            v - (1 << n) + 1
        } else {
            v
        }
    }

    fn symbol(&mut self, dc: bool, table: usize) -> Result<u8, String> {
        let t = if dc { &self.dc[table] } else { &self.ac[table] };
        let (max, offset) = (t.max, t.offset);
        let mut code = 0i32;
        for len in 1..=16 {
            code = (code << 1) | self.bit() as i32;
            if code <= max[len] {
                let t = if dc { &self.dc[table] } else { &self.ac[table] };
                return t
                    .values
                    .get((code + offset[len]) as usize)
                    .copied()
                    .ok_or_else(|| BROKEN.to_string());
            }
        }
        Err(BROKEN.to_string())
    }

    fn block(&mut self, m: usize, block: usize, scan: &Scan) -> Result<(), String> {
        let base = block * 64;
        if base + 64 > self.parts[m].coefs.len() {
            return Ok(());
        }
        match (scan.start == 0, scan.high == 0) {
            (true, true) => self.first_dc(m, base, scan)?,
            (true, false) => {
                if self.bit() == 1 {
                    self.parts[m].coefs[base] |= 1 << scan.low;
                }
            }
            (false, true) => self.first_ac(m, base, scan)?,
            (false, false) => self.refine_ac(m, base, scan)?,
        }
        Ok(())
    }

    fn first_dc(&mut self, m: usize, base: usize, scan: &Scan) -> Result<(), String> {
        let size = self.symbol(true, self.parts[m].dc)? as u32;
        let diff = self.receive(size);
        let c = &mut self.parts[m];
        c.pred += diff;
        c.coefs[base] = c.pred << scan.low;
        if scan.end > 0 {
            let all = Scan {
                members: Vec::new(),
                start: 1,
                end: scan.end,
                high: 0,
                low: scan.low,
            };
            self.first_ac(m, base, &all)?;
        }
        Ok(())
    }

    fn first_ac(&mut self, m: usize, base: usize, scan: &Scan) -> Result<(), String> {
        if self.eobrun > 0 {
            self.eobrun -= 1;
            return Ok(());
        }
        let mut k = scan.start;
        while k <= scan.end {
            let rs = self.symbol(false, self.parts[m].ac)?;
            let (r, s) = ((rs >> 4) as usize, (rs & 15) as u32);
            if s == 0 {
                if r < 15 {
                    self.eobrun = (1 << r) - 1;
                    if r > 0 {
                        self.eobrun += self.bits(r as u32) as u32;
                    }
                    return Ok(());
                }
                k += 16;
                continue;
            }
            k += r;
            let value = self.receive(s) << scan.low;
            if let Some(&slot) = ZIGZAG.get(k) {
                self.parts[m].coefs[base + slot] = value;
            }
            k += 1;
        }
        Ok(())
    }

    fn refine_ac(&mut self, m: usize, base: usize, scan: &Scan) -> Result<(), String> {
        let (plus, minus) = (1i32 << scan.low, -1i32 << scan.low);
        let mut k = scan.start;
        if self.eobrun == 0 {
            while k <= scan.end {
                let rs = self.symbol(false, self.parts[m].ac)?;
                let (mut r, s) = ((rs >> 4) as i32, rs & 15);
                let mut value = 0;
                if s != 0 {
                    value = if self.bit() == 1 { plus } else { minus };
                } else if r != 15 {
                    self.eobrun = 1 << r;
                    if r > 0 {
                        self.eobrun += self.bits(r as u32) as u32;
                    }
                    break;
                }
                while k <= scan.end {
                    let slot = base + ZIGZAG[k];
                    if self.parts[m].coefs[slot] != 0 {
                        self.refine(m, slot, plus, minus);
                    } else {
                        if r == 0 {
                            break;
                        }
                        r -= 1;
                    }
                    k += 1;
                }
                if value != 0 && k <= scan.end {
                    self.parts[m].coefs[base + ZIGZAG[k]] = value;
                }
                k += 1;
            }
        }
        if self.eobrun > 0 {
            while k <= scan.end {
                let slot = base + ZIGZAG[k];
                if self.parts[m].coefs[slot] != 0 {
                    self.refine(m, slot, plus, minus);
                }
                k += 1;
            }
            self.eobrun -= 1;
        }
        Ok(())
    }

    fn refine(&mut self, m: usize, slot: usize, plus: i32, minus: i32) {
        if self.bit() == 1 {
            let coef = &mut self.parts[m].coefs[slot];
            if *coef & plus == 0 {
                *coef += if *coef >= 0 { plus } else { minus };
            }
        }
    }

    fn image(&self) -> Result<Image, String> {
        if self.parts.is_empty() || self.width == 0 {
            return Err("JPEG has no frame".into());
        }
        let planes: Vec<Vec<u8>> = self.parts.iter().map(|c| self.plane(c)).collect();
        let mut rgba = Vec::with_capacity(self.width * self.height * 4);
        for y in 0..self.height {
            for x in 0..self.width {
                let at = |i: usize| {
                    let c = &self.parts[i];
                    let (px, py) = (x * c.h / self.hmax, y * c.v / self.vmax);
                    planes[i][py * c.blocks_w * 8 + px] as f32
                };
                let pixel = match self.parts.len() {
                    1 => {
                        let g = at(0) as u8;
                        [g, g, g]
                    }
                    _ if self.rgb => [at(0) as u8, at(1) as u8, at(2) as u8],
                    _ => ycc(at(0), at(1) - 128.0, at(2) - 128.0),
                };
                rgba.extend_from_slice(&[pixel[0], pixel[1], pixel[2], 255]);
            }
        }
        Ok(Image {
            width: self.width,
            height: self.height,
            rgba,
            alpha: false,
        })
    }

    fn plane(&self, c: &Component) -> Vec<u8> {
        let stride = c.blocks_w * 8;
        let mut out = vec![0u8; stride * c.blocks_h * 8];
        let q = &self.quant[c.table];
        let mut block = [0f32; 64];
        let cos = cosines();
        for by in 0..c.blocks_h {
            for bx in 0..c.blocks_w {
                let coefs = &c.coefs[(by * c.blocks_w + bx) * 64..][..64];
                for i in 0..64 {
                    block[i] = (coefs[i] * q[i]) as f32;
                }
                idct(&mut block, &cos);
                for y in 0..8 {
                    for x in 0..8 {
                        let v = (block[y * 8 + x] + 128.0).round().clamp(0.0, 255.0);
                        out[(by * 8 + y) * stride + bx * 8 + x] = v as u8;
                    }
                }
            }
        }
        out
    }
}

fn build(counts: &[usize; 17], values: Vec<u8>) -> Huffman {
    let mut table = Huffman {
        values,
        ..Default::default()
    };
    let (mut code, mut k) = (0i32, 0i32);
    for (len, &count) in counts.iter().enumerate().skip(1) {
        let n = count as i32;
        table.offset[len] = k - code;
        if n > 0 {
            code += n;
            k += n;
            table.max[len] = code - 1;
        } else {
            table.max[len] = -1;
        }
        code <<= 1;
    }
    table
}

fn ycc(y: f32, cb: f32, cr: f32) -> [u8; 3] {
    let clamp = |v: f32| v.round().clamp(0.0, 255.0) as u8;
    [
        clamp(y + 1.402 * cr),
        clamp(y - 0.344136 * cb - 0.714136 * cr),
        clamp(y + 1.772 * cb),
    ]
}

fn cosines() -> [[f32; 8]; 8] {
    let mut cos = [[0f32; 8]; 8];
    for (x, row) in cos.iter_mut().enumerate() {
        for (u, value) in row.iter_mut().enumerate() {
            let scale = if u == 0 {
                std::f32::consts::FRAC_1_SQRT_2
            } else {
                1.0
            };
            *value = scale * (((2 * x + 1) * u) as f32 * std::f32::consts::PI / 16.0).cos() / 2.0;
        }
    }
    cos
}

fn idct(block: &mut [f32; 64], cos: &[[f32; 8]; 8]) {
    let mut temp = [0f32; 64];
    for y in 0..8 {
        for x in 0..8 {
            temp[y * 8 + x] = (0..8).map(|u| cos[x][u] * block[y * 8 + u]).sum();
        }
    }
    for x in 0..8 {
        for y in 0..8 {
            block[y * 8 + x] = (0..8).map(|v| cos[y][v] * temp[v * 8 + x]).sum();
        }
    }
}
