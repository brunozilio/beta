use std::fs::File;
use std::io::Read;

use encoding::base64;
use encoding::hmac::hmac_sha256;

pub const NONCE: usize = 32;
const LINK: &[u8] = b"browser hub link";
const SOCKET: &[u8] = b"browser socket";
const ADDRESS: &[u8] = b"browser address";
const ADDRESSED: usize = 16;

pub fn link_key(key: &[u8]) -> [u8; 32] {
    hmac_sha256(key, LINK)
}

pub fn socket_key(key: &[u8]) -> [u8; 32] {
    hmac_sha256(key, SOCKET)
}

pub fn address(key: &[u8]) -> String {
    let told = hmac_sha256(key, ADDRESS);
    told[..ADDRESSED]
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

pub fn nonce() -> Result<[u8; NONCE], String> {
    let mut bytes = [0u8; NONCE];
    File::open("/dev/urandom")
        .and_then(|mut source| source.read_exact(&mut bytes))
        .map_err(|e| format!("cannot read /dev/urandom for the browser link: {e}"))?;
    Ok(bytes)
}

pub fn signed(key: &[u8; 32], role: &str, parts: &[&[u8]]) -> String {
    let mut message = role.as_bytes().to_vec();
    for part in parts {
        message.extend_from_slice(part);
    }
    base64::encode(&hmac_sha256(key, &message))
}

pub fn same(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

pub fn nonce_of(text: &str) -> Option<[u8; NONCE]> {
    base64::decode(text).ok()?.try_into().ok()
}

#[cfg(test)]
mod tests;
