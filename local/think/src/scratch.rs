use crate::gpu::Device;
use apple::gpu::Buffer;

pub const CHUNK: usize = 512;
pub const WIDTH: usize = 2048;
pub const STREAMS: usize = 4;
pub const WIDE: usize = WIDTH * STREAMS;
pub const CHOSEN: usize = 8;
pub const INNER: usize = 512;
pub const READS: [usize; 5] = [20, 24, 28, 32, 36];

pub struct Scratch {
    pub x: Buffer,
    pub y: Buffer,
    pub weights: Buffer,
    pub tree: Buffer,
    pub path: Buffer,
    pub mixing: Buffer,
    pub arrivals: Buffer,
    pub low: Buffer,
    pub up: Buffer,
    pub h: Buffer,
    pub branch: Buffer,
    pub packed: Buffer,
    pub gates: Buffer,
    pub conv: Buffer,
    pub q: Buffer,
    pub k: Buffer,
    pub v: Buffer,
    pub heads: Buffer,
    pub out: Buffer,
    pub router: Buffer,
    pub chosen: Buffer,
    pub shares: Buffer,
    pub act: Buffer,
    pub list: Buffer,
    pub tiles: Buffer,
    pub grids: Buffer,
    pub routed: Buffer,
    pub ys: Buffer,
    pub shared: Buffer,
    pub found: Buffer,
    pub keys: Buffer,
    pub gated: Buffer,
    pub capture: Buffer,
}

impl Scratch {
    pub fn open(device: &Device) -> Result<Scratch, String> {
        let make = |width: usize| device.zeros(CHUNK * width);
        Ok(Scratch {
            x: make(WIDE)?,
            y: make(WIDE)?,
            weights: make(STREAMS)?,
            tree: make(4)?,
            path: make(1)?,
            mixing: make(STREAMS * STREAMS)?,
            arrivals: make(1)?,
            low: make(256)?,
            up: make(WIDE)?,
            h: make(WIDTH)?,
            branch: make(WIDTH)?,
            packed: make(crate::gdn::PACKED)?,
            gates: make(64)?,
            conv: make(WIDE)?,
            q: make(4096)?,
            k: make(2048)?,
            v: make(512)?,
            heads: make(4096)?,
            out: make(4096)?,
            router: make(264)?,
            chosen: make(CHOSEN)?,
            shares: make(CHOSEN)?,
            act: make((CHOSEN + 1) * INNER)?,
            list: make(CHOSEN + 1)?,
            tiles: device.zeros(1 + 3 * crate::experts::most_tiles(CHUNK))?,
            grids: device.zeros(8)?,
            routed: device.zeros(1)?,
            ys: make((CHOSEN + 1) * WIDTH)?,
            shared: make(WIDTH)?,
            found: make(WIDTH)?,
            keys: make(WIDE)?,
            gated: make(WIDE)?,
            capture: make(READS.len() * WIDTH)?,
        })
    }
}
