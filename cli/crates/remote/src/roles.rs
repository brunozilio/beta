use std::path::Path;

use encoding::hmac::hmac_sha256;

use crate::files::{self, same};

pub const WRONG_KEY: &str = "wrong remote key";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Control,
    Session,
    Viewer,
}

impl Role {
    fn label(self) -> &'static [u8] {
        match self {
            Role::Control => b"remote daemon control",
            Role::Session => b"remote daemon session",
            Role::Viewer => b"remote daemon viewer",
        }
    }

    pub fn key(self, secret: &str) -> String {
        hexed(&hmac_sha256(secret.as_bytes(), self.label()))
    }

    pub fn held(self, home: &Path) -> Result<String, String> {
        Ok(self.key(&files::secret(home)?))
    }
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

const PROVING: &[u8] = b"remote daemon proof";
const NONCE_BYTES: usize = 32;
pub const DAEMON_SIDE: &str = "daemon";
pub const CLIENT_SIDE: &str = "client";

pub struct Keys {
    control: String,
    session: String,
    viewer: String,
    phone: String,
    pub proving: String,
}

impl Keys {
    pub fn of(home: &Path) -> Result<Keys, String> {
        let secret = files::secret(home)?;
        Ok(Keys {
            control: Role::Control.key(&secret),
            session: Role::Session.key(&secret),
            viewer: Role::Viewer.key(&secret),
            phone: files::key(home)?,
            proving: proving(&secret),
        })
    }

    pub fn pairs(&self, given: &str) -> bool {
        same(given, &self.phone)
    }

    pub fn admits(&self, kind: &str, given: &str) -> bool {
        self.fits(kind, |key| same(given, key))
    }

    pub fn proves(&self, kind: &str, proof: &str, nonces: &[&str]) -> bool {
        self.fits(kind, |key| same(proof, &signed(key, CLIENT_SIDE, nonces)))
    }

    fn fits(&self, kind: &str, fits: impl Fn(&String) -> bool) -> bool {
        match kind {
            "ping" => [&self.control, &self.session, &self.viewer, &self.phone]
                .into_iter()
                .fold(false, |any, key| any | fits(key)),
            "stop" | "phones" | "status" | "page" | "web" | "dismiss" | "update" => {
                fits(&self.control)
            }
            "register" => fits(&self.session),
            "view" => fits(&self.viewer),
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests;
