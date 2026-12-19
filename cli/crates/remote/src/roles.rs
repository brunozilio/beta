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
        let derived = hmac_sha256(secret.as_bytes(), self.label());
        derived.iter().map(|byte| format!("{byte:02x}")).collect()
    }

    pub fn held(self, home: &Path) -> Result<String, String> {
        Ok(self.key(&files::secret(home)?))
    }
}

pub struct Keys {
    control: String,
    session: String,
    viewer: String,
    phone: String,
}

impl Keys {
    pub fn of(home: &Path) -> Result<Keys, String> {
        let secret = files::secret(home)?;
        Ok(Keys {
            control: Role::Control.key(&secret),
            session: Role::Session.key(&secret),
            viewer: Role::Viewer.key(&secret),
            phone: files::key(home)?,
        })
    }

    pub fn pairs(&self, given: &str) -> bool {
        same(given, &self.phone)
    }

    pub fn admits(&self, kind: &str, given: &str) -> bool {
        let fits = |key: &String| same(given, key);
        match kind {
            "ping" => [&self.control, &self.session, &self.viewer, &self.phone]
                .into_iter()
                .fold(false, |any, key| any | fits(key)),
            "stop" | "phones" | "status" | "page" | "web" | "dismiss" => fits(&self.control),
            "register" => fits(&self.session),
            "view" => fits(&self.viewer),
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests;
