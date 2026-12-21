use super::Link;
use crate::value::{object, string};

impl Link {
    pub fn connect_to(&self, phone: u64, address: &str) {
        let body = vec![("type", string("connect")), ("address", string(address))];
        self.out(phone, object(body));
    }

    pub fn disconnect(&self, phone: u64) {
        self.out(phone, object(vec![("type", string("disconnect"))]));
    }

    pub fn voice_to(&self, phone: u64, name: &str) {
        let body = vec![("type", string("voice")), ("name", string(name))];
        self.out(phone, object(body));
    }

    pub fn spoken_to(&self, phone: u64, kind: &str, text: &str) {
        let body = vec![
            ("type", string("spoken")),
            ("kind", string(kind)),
            ("text", string(text)),
        ];
        self.out(phone, object(body));
    }
}

#[cfg(test)]
mod tests;
