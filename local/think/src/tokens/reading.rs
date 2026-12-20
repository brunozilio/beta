use super::Tokens;

#[derive(Default)]
pub struct Reading {
    held: Vec<u8>,
}

impl Reading {
    pub fn read(&mut self, tokens: &Tokens, id: u32) -> String {
        if !tokens.is_special(id) {
            self.held.extend_from_slice(tokens.bytes(id));
        }
        self.take(false)
    }

    pub fn flush(&mut self) -> String {
        self.take(true)
    }

    fn take(&mut self, all: bool) -> String {
        let mut text = String::new();
        let mut at = 0;
        while at < self.held.len() {
            let rest = self.held.get(at..).unwrap_or_default();
            let error = match std::str::from_utf8(rest) {
                Ok(valid) => {
                    text.push_str(valid);
                    at = self.held.len();
                    break;
                }
                Err(error) => error,
            };
            let valid = rest.get(..error.valid_up_to()).unwrap_or_default();
            text.push_str(&String::from_utf8_lossy(valid));
            at += error.valid_up_to();
            match error.error_len() {
                Some(length) => at += length,
                None if all => at = self.held.len(),
                None => break,
            }
            text.push('\u{FFFD}');
        }
        self.held.drain(..at);
        text
    }
}
