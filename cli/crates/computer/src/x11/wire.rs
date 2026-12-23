pub struct Request(Vec<u8>);

impl Request {
    pub fn new(opcode: u8, detail: u8) -> Request {
        Request(vec![opcode, detail, 0, 0])
    }

    pub fn u8(&mut self, value: u8) -> &mut Request {
        self.0.push(value);
        self
    }

    pub fn u16(&mut self, value: u16) -> &mut Request {
        self.0.extend_from_slice(&value.to_le_bytes());
        self
    }

    pub fn i16(&mut self, value: i32) -> &mut Request {
        let value = value.clamp(i32::from(i16::MIN), i32::from(i16::MAX));
        self.u16(value as u16)
    }

    pub fn u32(&mut self, value: u32) -> &mut Request {
        self.0.extend_from_slice(&value.to_le_bytes());
        self
    }

    pub fn bytes(&mut self, value: &[u8]) -> &mut Request {
        self.0.extend_from_slice(value);
        self
    }

    pub fn done(mut self) -> Vec<u8> {
        self.0.resize(self.0.len().div_ceil(4) * 4, 0);
        let length = (self.0.len() / 4) as u16;
        self.0[2..4].copy_from_slice(&length.to_le_bytes());
        self.0
    }
}

pub fn u16_at(bytes: &[u8], at: usize) -> u16 {
    let found = bytes.get(at..at + 2).and_then(|each| each.try_into().ok());
    found.map_or(0, u16::from_le_bytes)
}

pub fn i16_at(bytes: &[u8], at: usize) -> i32 {
    i32::from(u16_at(bytes, at) as i16)
}

pub fn u32_at(bytes: &[u8], at: usize) -> u32 {
    let found = bytes.get(at..at + 4).and_then(|each| each.try_into().ok());
    found.map_or(0, u32::from_le_bytes)
}
