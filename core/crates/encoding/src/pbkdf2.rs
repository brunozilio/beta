use crate::sha256::{START, compress, sha256};

const BLOCK: usize = 64;

fn seeded(key: &[u8; BLOCK], pad: u8) -> [u32; 8] {
    let mut state = START;
    compress(&mut state, &key.map(|byte| byte ^ pad));
    state
}

fn finished(mut state: [u32; 8], message: &[u8]) -> [u32; 8] {
    let bits = ((BLOCK + message.len()) as u64) * 8;
    let mut padded = message.to_vec();
    padded.push(0x80);
    while padded.len() % BLOCK != 56 {
        padded.push(0);
    }
    padded.extend_from_slice(&bits.to_be_bytes());
    for block in padded.as_chunks::<BLOCK>().0 {
        compress(&mut state, block);
    }
    state
}

fn digested(mut state: [u32; 8], digest: [u32; 8]) -> [u32; 8] {
    let mut block = [0u8; BLOCK];
    block[..32].copy_from_slice(&bytes(digest));
    block[32] = 0x80;
    block[56..].copy_from_slice(&(((BLOCK + 32) as u64) * 8).to_be_bytes());
    compress(&mut state, &block);
    state
}

fn bytes(state: [u32; 8]) -> [u8; 32] {
    let mut out = [0u8; 32];
    for (slot, word) in out.as_chunks_mut::<4>().0.iter_mut().zip(state) {
        *slot = word.to_be_bytes();
    }
    out
}

pub fn pbkdf2_sha256(password: &[u8], salt: &[u8], rounds: u32) -> [u8; 32] {
    let mut key = [0u8; BLOCK];
    if password.len() > BLOCK {
        key[..32].copy_from_slice(&sha256(password));
    } else {
        key[..password.len()].copy_from_slice(password);
    }
    let (inner, outer) = (seeded(&key, 0x36), seeded(&key, 0x5c));
    let first = [salt, &1u32.to_be_bytes()].concat();
    let mut step = digested(outer, finished(inner, &first));
    let mut out = step;
    for _ in 1..rounds {
        step = digested(outer, digested(inner, step));
        for (slot, word) in out.iter_mut().zip(step) {
            *slot ^= word;
        }
    }
    bytes(out)
}

#[cfg(test)]
mod tests;
