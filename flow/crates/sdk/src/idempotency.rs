const OFFSET: u128 = 0x6c62_272e_07bb_0142_62b8_2175_6295_c58d;
const PRIME: u128 = 0x0000_0000_0100_0000_0000_0000_0000_013b;

pub fn fnv1a(bytes: &[u8]) -> u128 {
    bytes.iter().fold(OFFSET, |hash, byte| {
        (hash ^ u128::from(*byte)).wrapping_mul(PRIME)
    })
}

pub fn key(run: &str, node: &str, visit: u32, attempt: u32) -> String {
    let mut framed = Vec::new();
    for part in [run, node] {
        framed.extend_from_slice(&(part.len() as u64).to_be_bytes());
        framed.extend_from_slice(part.as_bytes());
    }
    framed.extend_from_slice(&visit.to_be_bytes());
    framed.extend_from_slice(&attempt.to_be_bytes());
    format!("{:032x}", fnv1a(&framed))
}

#[cfg(test)]
mod tests;
