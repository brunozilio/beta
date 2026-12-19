use crate::site::object;
use access::Passkey;
use encoding::base64;
use json::Value;
use passkey::Expected;
use std::time::{SystemTime, UNIX_EPOCH};

pub struct Place {
    pub origin: String,
    pub rp: String,
}

impl Place {
    pub fn expected<'a>(&'a self, challenge: &'a [u8]) -> Expected<'a> {
        Expected {
            challenge,
            origin: &self.origin,
            rp: &self.rp,
        }
    }
}

pub struct Body(pub Value);

impl Body {
    pub fn text(&self, name: &str) -> &str {
        self.0.get(name).and_then(Value::as_str).unwrap_or("")
    }

    pub fn bytes(&self, name: &str) -> Vec<u8> {
        base64::decode(self.text(name)).unwrap_or_default()
    }
}

pub struct Refused(pub u16, pub String);

pub fn no(status: u16, text: &str) -> Refused {
    Refused(status, text.to_string())
}

pub fn text(value: &str) -> Value {
    Value::String(value.to_string())
}

pub fn now() -> u64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    since.map_or(0, |since| since.as_millis() as u64)
}

pub fn listed(passkeys: &[Passkey]) -> Value {
    let each = |passkey: &Passkey| {
        object(vec![
            ("id", text(&passkey.id)),
            ("name", text(&passkey.name)),
            ("added", Value::Number(passkey.added as f64)),
            ("used", Value::Number(passkey.used as f64)),
        ])
    };
    Value::Array(passkeys.iter().map(each).collect())
}
