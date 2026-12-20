pub const SAMPLE: u32 = 4;
const LINEAR: u32 = u32::from_be_bytes(*b"lpcm");
const FLOAT_PACKED: u32 = 1 | 8;

#[repr(C)]
pub struct Format {
    rate: f64,
    kind: u32,
    flags: u32,
    packet_bytes: u32,
    packet_frames: u32,
    frame_bytes: u32,
    channels: u32,
    channel_bits: u32,
    reserved: u32,
}

#[repr(C)]
pub struct Description {
    pub kind: u32,
    pub subtype: u32,
    pub maker: u32,
    pub flags: u32,
    pub mask: u32,
}

#[repr(C)]
pub struct Piece {
    pub channels: u32,
    pub bytes: u32,
    pub data: *mut std::ffi::c_void,
}

#[repr(C)]
pub struct Pieces {
    pub count: u32,
    pub first: Piece,
}

pub fn format(rate: u32) -> Format {
    Format {
        rate: f64::from(rate),
        kind: LINEAR,
        flags: FLOAT_PACKED,
        packet_bytes: SAMPLE,
        packet_frames: 1,
        frame_bytes: SAMPLE,
        channels: 1,
        channel_bits: SAMPLE * 8,
        reserved: 0,
    }
}
