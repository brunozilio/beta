const LOCAL: u32 = 0x0403_4b50;
const CENTRAL: u32 = 0x0201_4b50;
const END: u32 = 0x0605_4b50;
const NEEDED: u16 = 20;
const UTF8: u16 = 1 << 11;
const FIRST_DAY: u16 = (1 << 5) | 1;

pub fn stored(files: &[(String, Vec<u8>)]) -> Vec<u8> {
    let mut archive = Vec::new();
    let mut listed = Vec::new();
    for (name, bytes) in files {
        let at = archive.len() as u32;
        let described = described(name, bytes);
        archive.extend(LOCAL.to_le_bytes());
        archive.extend(&described);
        archive.extend(name.as_bytes());
        archive.extend(bytes);
        listed.extend(CENTRAL.to_le_bytes());
        listed.extend(NEEDED.to_le_bytes());
        listed.extend(&described);
        listed.extend([0; 10]);
        listed.extend(at.to_le_bytes());
        listed.extend(name.as_bytes());
    }
    let (start, count) = (archive.len() as u32, files.len() as u16);
    archive.extend(&listed);
    archive.extend(END.to_le_bytes());
    archive.extend([0; 4]);
    archive.extend(count.to_le_bytes());
    archive.extend(count.to_le_bytes());
    archive.extend((listed.len() as u32).to_le_bytes());
    archive.extend(start.to_le_bytes());
    archive.extend([0; 2]);
    archive
}

fn described(name: &str, bytes: &[u8]) -> Vec<u8> {
    let size = (bytes.len() as u32).to_le_bytes();
    let mut told = Vec::new();
    for half in [NEEDED, UTF8, 0, 0, FIRST_DAY] {
        told.extend(half.to_le_bytes());
    }
    told.extend(checksum(bytes).to_le_bytes());
    told.extend(size);
    told.extend(size);
    told.extend((name.len() as u16).to_le_bytes());
    told.extend([0; 2]);
    told
}

fn checksum(bytes: &[u8]) -> u32 {
    let folded = bytes.iter().fold(u32::MAX, |sum, byte| {
        (0..8).fold(sum ^ u32::from(*byte), |sum, _| {
            (sum >> 1) ^ (0xedb8_8320 & (sum & 1).wrapping_neg())
        })
    });
    !folded
}

#[cfg(test)]
mod tests;
