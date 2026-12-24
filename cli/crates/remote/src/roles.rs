use std::path::Path;

use encoding::hmac::hmac_sha256;

use crate::files::{self, same};

pub const WRONG_KEY: &str = "wrong remote key";

pub fn control(secret: &str) -> String {
    hexed(&hmac_sha256(secret.as_bytes(), CONTROL))
}

pub fn proving(secret: &str) -> String {
    hexed(&hmac_sha256(secret.as_bytes(), PROVING))
}

pub fn signed(key: &str, side: &str, nonces: &[&str]) -> String {
    let message = format!("{side}\n{}", nonces.join("\n"));
    hexed(&hmac_sha256(key.as_bytes(), message.as_bytes()))
}

pub fn is_nonce(text: &str) -> bool {
    text.len() == NONCE_BYTES * 2 && text.bytes().all(|byte| byte.is_ascii_hexdigit())
}

pub fn nonce() -> Result<String, String> {
    files::random(NONCE_BYTES)
}

fn hexed(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

const CONTROL: &[u8] = b"remote daemon control";
const PROVING: &[u8] = b"remote daemon proof";
const NONCE_BYTES: usize = 32;
pub const DAEMON_SIDE: &str = "daemon";
pub const CLIENT_SIDE: &str = "client";

const KINDS: [&str; 6] = ["ping", "stop", "status", "page", "web", "update"];

pub struct Keys {
    control: String,
    pub proving: String,
}

impl Keys {
    pub fn of(home: &Path) -> Result<Keys, String> {
        let secret = files::secret(home)?;
        Ok(Keys {
            control: control(&secret),
            proving: proving(&secret),
        })
    }

    pub fn proves(&self, kind: &str, proof: &str, nonces: &[&str]) -> bool {
        KINDS.contains(&kind) && same(proof, &signed(&self.control, CLIENT_SIDE, nonces))
    }
}

#[cfg(test)]
mod tests;
