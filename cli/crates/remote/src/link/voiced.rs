use super::Link;
use crate::value::{object, string};

impl Link {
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
