use crate::image::Image;
use crate::inflate::zlib;

const SIGNATURE: [u8; 8] = [137, 80, 78, 71, 13, 10, 26, 10];
const PASSES: [(usize, usize, usize, usize); 7] = [
    (0, 0, 8, 8),
    (4, 0, 8, 8),
    (0, 4, 4, 8),
    (2, 0, 4, 4),
    (0, 2, 2, 4),
    (1, 0, 2, 2),
    (0, 1, 1, 2),
];

pub fn is_png(data: &[u8]) -> bool {
    data.starts_with(&SIGNATURE)
}

struct Header {
    width: usize,
    height: usize,
    depth: usize,
    color: u8,
    interlaced: bool,
}

struct Chunks {
    header: Header,
    palette: Vec<[u8; 3]>,
    alpha: Vec<u8>,
    data: Vec<u8>,
}

impl Header {
    fn channels(&self) -> usize {
        match self.color {
            0 | 3 => 1,
            2 => 3,
            4 => 2,
            _ => 4,
        }
    }

    fn bits_per_pixel(&self) -> usize {
        self.channels() * self.depth
    }
}

pub fn decode(data: &[u8]) -> Result<Image, String> {
    let chunks = chunks(data)?;
    let raw = zlib(&chunks.data).map_err(|e| format!("PNG: {e}"))?;
    let h = &chunks.header;
    let mut samples = vec![0u16; h.width * h.height * h.channels()];
    let passes: &[(usize, usize, usize, usize)] = if h.interlaced {
        &PASSES
    } else {
        &[(0, 0, 1, 1)]
    };
    let mut at = 0;
    for &(x0, y0, dx, dy) in passes {
        let w = (h.width + dx - 1 - x0) / dx;
        let rows = (h.height + dy - 1 - y0) / dy;
        if w == 0 || rows == 0 {
            continue;
        }
        let pass = unfilter(raw.get(at..).ok_or("PNG data is short")?, w, rows, h)?;
        at += rows * (1 + (w * h.bits_per_pixel()).div_ceil(8));
        place(&pass, (x0, y0, dx, dy), (w, rows), h, &mut samples);
    }
    Ok(to_image(&chunks, &samples))
}

fn chunks(data: &[u8]) -> Result<Chunks, String> {
    if !is_png(data) {
        return Err("not a PNG file".into());
    }
    let mut at = 8;
    let mut header = None;
    let (mut palette, mut alpha, mut idat) = (Vec::new(), Vec::new(), Vec::new());
    while at + 8 <= data.len() {
        let len = u32::from_be_bytes([data[at], data[at + 1], data[at + 2], data[at + 3]]) as usize;
        let kind = &data[at + 4..at + 8];
        let body = data.get(at + 8..at + 8 + len).ok_or("PNG chunk is cut")?;
        match kind {
            b"IHDR" => header = Some(read_header(body)?),
            b"PLTE" => palette = body.as_chunks::<3>().0.to_vec(),
            b"tRNS" => alpha = body.to_vec(),
            b"IDAT" => idat.extend_from_slice(body),
            b"IEND" => break,
            _ => {}
        }
        at += 12 + len;
    }
    let header = header.ok_or("PNG has no header")?;
    Ok(Chunks {
        header,
        palette,
        alpha,
        data: idat,
    })
}

fn read_header(body: &[u8]) -> Result<Header, String> {
    let [
        w0,
        w1,
        w2,
        w3,
        h0,
        h1,
        h2,
        h3,
        depth,
        color,
        _,
        _,
        interlace,
        ..,
    ] = body[..]
    else {
        return Err("PNG header is cut".into());
    };
    let header = Header {
        width: u32::from_be_bytes([w0, w1, w2, w3]) as usize,
        height: u32::from_be_bytes([h0, h1, h2, h3]) as usize,
        depth: depth as usize,
        color,
        interlaced: interlace == 1,
    };
    let fine = matches!(
        (color, depth),
        (0, 1 | 2 | 4 | 8 | 16) | (3, 1 | 2 | 4 | 8) | (2 | 4 | 6, 8 | 16)
    );
    match fine && header.width > 0 && header.height > 0 {
        true => Ok(header),
        false => Err(format!(
            "PNG color type {color} at depth {depth} is not supported"
        )),
    }
}

fn unfilter(raw: &[u8], width: usize, rows: usize, h: &Header) -> Result<Vec<u8>, String> {
    let stride = (width * h.bits_per_pixel()).div_ceil(8);
    let step = h.bits_per_pixel().div_ceil(8);
    let mut out = vec![0u8; stride * rows];
    for y in 0..rows {
        let line = raw
            .get(y * (stride + 1)..(y + 1) * (stride + 1))
            .ok_or("PNG data is short")?;
        let (filter, line) = (line[0], &line[1..]);
        for x in 0..stride {
            let a = if x >= step {
                out[y * stride + x - step]
            } else {
                0
            };
            let b = if y > 0 { out[(y - 1) * stride + x] } else { 0 };
            let c = if x >= step && y > 0 {
                out[(y - 1) * stride + x - step]
            } else {
                0
            };
            let predicted = match filter {
                0 => 0,
                1 => a,
                2 => b,
                3 => ((a as u16 + b as u16) / 2) as u8,
                4 => paeth(a, b, c),
                _ => return Err(format!("PNG filter {filter} is unknown")),
            };
            out[y * stride + x] = line[x].wrapping_add(predicted);
        }
    }
    Ok(out)
}

fn paeth(a: u8, b: u8, c: u8) -> u8 {
    let p = a as i16 + b as i16 - c as i16;
    let (pa, pb, pc) = (
        (p - a as i16).abs(),
        (p - b as i16).abs(),
        (p - c as i16).abs(),
    );
    if pa <= pb && pa <= pc {
        a
    } else if pb <= pc {
        b
    } else {
        c
    }
}

fn place(
    pass: &[u8],
    grid: (usize, usize, usize, usize),
    size: (usize, usize),
    h: &Header,
    out: &mut [u16],
) {
    let (x0, y0, dx, dy) = grid;
    let (w, rows) = size;
    let channels = h.channels();
    let stride = (w * h.bits_per_pixel()).div_ceil(8);
    for y in 0..rows {
        let line = &pass[y * stride..(y + 1) * stride];
        for x in 0..w {
            let target = ((y0 + y * dy) * h.width + x0 + x * dx) * channels;
            for c in 0..channels {
                out[target + c] = sample(line, x * channels + c, h.depth);
            }
        }
    }
}

fn sample(line: &[u8], index: usize, depth: usize) -> u16 {
    match depth {
        16 => u16::from_be_bytes([line[index * 2], line[index * 2 + 1]]),
        8 => line[index] as u16,
        _ => {
            let bit = index * depth;
            let shift = 8 - depth - bit % 8;
            ((line[bit / 8] >> shift) & ((1 << depth) - 1) as u8) as u16
        }
    }
}

fn to_image(chunks: &Chunks, samples: &[u16]) -> Image {
    let h = &chunks.header;
    let scale = |v: u16| -> u8 {
        match h.depth {
            16 => (v >> 8) as u8,
            8 => v as u8,
            d => (v as u32 * 255 / ((1 << d) - 1)) as u8,
        }
    };
    let key = |c: usize| {
        chunks
            .alpha
            .get(c * 2..c * 2 + 2)
            .map(|b| u16::from_be_bytes([b[0], b[1]]))
    };
    let mut rgba = Vec::with_capacity(h.width * h.height * 4);
    for p in samples.chunks_exact(h.channels()) {
        let pixel = match h.color {
            0 => {
                let g = scale(p[0]);
                [g, g, g, if key(0) == Some(p[0]) { 0 } else { 255 }]
            }
            2 => {
                let hidden = key(0) == Some(p[0]) && key(1) == Some(p[1]) && key(2) == Some(p[2]);
                [
                    scale(p[0]),
                    scale(p[1]),
                    scale(p[2]),
                    if hidden { 0 } else { 255 },
                ]
            }
            3 => {
                let [r, g, b] = chunks
                    .palette
                    .get(p[0] as usize)
                    .copied()
                    .unwrap_or([0, 0, 0]);
                [
                    r,
                    g,
                    b,
                    chunks.alpha.get(p[0] as usize).copied().unwrap_or(255),
                ]
            }
            4 => {
                let g = scale(p[0]);
                [g, g, g, scale(p[1])]
            }
            _ => [scale(p[0]), scale(p[1]), scale(p[2]), scale(p[3])],
        };
        rgba.extend_from_slice(&pixel);
    }
    let alpha = matches!(h.color, 4 | 6) || !chunks.alpha.is_empty();
    Image {
        width: h.width,
        height: h.height,
        rgba,
        alpha,
    }
}
