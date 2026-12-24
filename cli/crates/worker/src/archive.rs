const BLOCK: usize = 512;
const SUMMED: usize = 148;

fn written(header: &mut [u8], at: usize, text: &str) {
    for (place, byte) in header.iter_mut().skip(at).zip(text.bytes()) {
        *place = byte;
    }
}

pub fn member(name: &str, bytes: &[u8]) -> Vec<u8> {
    let mut header = vec![0u8; BLOCK];
    written(&mut header, 0, name);
    written(&mut header, 100, "0000600");
    written(&mut header, 108, "0000000");
    written(&mut header, 116, "0000000");
    written(&mut header, 124, &format!("{:011o}", bytes.len()));
    written(&mut header, 136, "00000000000");
    written(&mut header, SUMMED, "        ");
    written(&mut header, 156, "0");
    written(&mut header, 257, "ustar");
    written(&mut header, 263, "00");
    let sum: u32 = header.iter().map(|byte| u32::from(*byte)).sum();
    written(&mut header, SUMMED, &format!("{sum:06o}\0 "));
    header.extend_from_slice(bytes);
    header.resize(header.len().div_ceil(BLOCK) * BLOCK, 0);
    header
}

pub fn end() -> Vec<u8> {
    vec![0u8; BLOCK * 2]
}

#[cfg(test)]
mod tests;
