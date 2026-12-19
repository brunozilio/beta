mod decode;
mod encode;
mod strings;

use decode::read_key;
pub use encode::encode;

const ESC: char = '\x1b';
const PASTE_START: &str = "\x1b[200~";
const PASTE_END: &str = "\x1b[201~";
const PASTE_IDLE: usize = 60;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Key {
    Text(String),
    Paste(String),
    PasteImage,
    Expand,
    BackTab,
    Enter,
    Newline,
    Tab,
    Backspace,
    Delete,
    Left,
    Right,
    Up,
    Down,
    Home,
    End,
    WordLeft,
    WordRight,
    PageUp,
    PageDown,
    WheelUp(usize, usize),
    WheelDown(usize, usize),
    Press(usize, usize),
    Drag(usize, usize),
    Release(usize, usize),
    KillBefore,
    KillAfter,
    KillWord,
    Undo,
    Redo,
    Remove,
    Escape,
    Background { light: bool },
    Resize { columns: usize, rows: usize },
    Interrupt,
    Eof,
    Unknown,
}

#[derive(Debug, Default)]
pub struct KeyParser {
    pending: Vec<u8>,
    paste: Option<String>,
    string: Option<String>,
    idle: usize,
}

impl KeyParser {
    pub fn new() -> KeyParser {
        KeyParser::default()
    }

    pub fn feed(&mut self, bytes: &[u8]) -> Vec<Key> {
        self.idle = 0;
        self.pending.extend_from_slice(bytes);
        let mut text = take_text(&mut self.pending);
        let whole = text.len() - unfinished(&text).len();
        self.pending.splice(..0, text.bytes().skip(whole));
        text.truncate(whole);
        let mut keys = Vec::new();
        self.parse(&text, &mut keys);
        keys
    }

    pub fn waiting(&self) -> bool {
        !self.pending.is_empty() || self.string.is_some() || self.paste.is_some()
    }

    pub fn flush(&mut self) -> Vec<Key> {
        let mut keys = Vec::new();
        if self.paste.is_some() {
            self.idle += 1;
            if self.idle >= PASTE_IDLE {
                let mut text = self.paste.take().unwrap_or_default();
                text.push_str(&take_text(&mut self.pending));
                keys.push(Key::Paste(normalize_newlines(&text)));
                return keys;
            }
            if self.holds_paste_end() {
                return keys;
            }
        }
        let text = take_text(&mut self.pending);
        self.parse(&text, &mut keys);
        if self.string.take().is_some() {
            keys.push(Key::Unknown);
        }
        keys
    }

    pub fn feed_whole(&mut self, bytes: &[u8]) -> Vec<Key> {
        let mut keys = self.feed(bytes);
        keys.extend(self.flush());
        keys
    }

    fn holds_paste_end(&self) -> bool {
        std::str::from_utf8(&self.pending)
            .is_ok_and(|held| !held.is_empty() && PASTE_END.starts_with(held))
    }

    fn parse(&mut self, mut rest: &str, keys: &mut Vec<Key>) {
        while let Some(first) = rest.chars().next() {
            if self.paste.is_some() {
                rest = self.take_paste(rest, keys);
            } else if self.string.is_some() {
                rest = self.take_string(rest, keys);
            } else if let Some(after) = rest.strip_prefix(PASTE_START) {
                self.paste = Some(String::new());
                rest = after;
            } else if let Some((kind, used)) = strings::opens(rest) {
                self.string = Some(kind.to_string());
                rest = &rest[used..];
            } else {
                let (key, used) = read_key(rest, first);
                keys.push(key);
                rest = &rest[used..];
            }
        }
    }

    fn take_string<'a>(&mut self, rest: &'a str, keys: &mut Vec<Key>) -> &'a str {
        let mut body = self.string.take().unwrap_or_default();
        let found = strings::end(rest, strings::kind(&body));
        let (text, used) = found.unwrap_or((rest.len(), rest.len()));
        strings::keep(&mut body, &rest[..text]);
        match found {
            Some(_) => keys.push(strings::key(&body)),
            None => self.string = Some(body),
        }
        &rest[used..]
    }

    fn take_paste<'a>(&mut self, rest: &'a str, keys: &mut Vec<Key>) -> &'a str {
        match rest.find(PASTE_END) {
            None => {
                self.paste.get_or_insert_default().push_str(rest);
                ""
            }
            Some(at) => {
                let mut text = self.paste.take().unwrap_or_default();
                text.push_str(&rest[..at]);
                keys.push(Key::Paste(normalize_newlines(&text)));
                &rest[at + PASTE_END.len()..]
            }
        }
    }
}

fn unfinished(text: &str) -> &str {
    let tail = text.rfind(ESC).map_or("", |at| &text[at..]);
    let lone = tail == "\x1b";
    let open = tail.starts_with("\x1b[") && escape_len(tail) == tail.len() && !ends_sequence(tail);
    if lone || open { tail } else { "" }
}

fn ends_sequence(tail: &str) -> bool {
    tail.ends_with(|c: char| c.is_ascii_alphabetic() || c == '~')
}

fn take_text(pending: &mut Vec<u8>) -> String {
    let mut text = String::new();
    loop {
        match std::str::from_utf8(pending) {
            Ok(valid) => {
                text.push_str(valid);
                pending.clear();
                return text;
            }
            Err(error) => {
                let valid = error.valid_up_to();
                text.push_str(std::str::from_utf8(&pending[..valid]).unwrap_or_default());
                match error.error_len() {
                    Some(bad) => {
                        text.push('\u{FFFD}');
                        pending.drain(..valid + bad);
                    }
                    None => {
                        pending.drain(..valid);
                        return text;
                    }
                }
            }
        }
    }
}

fn normalize_newlines(text: &str) -> String {
    text.replace("\r\n", "\n").replace('\r', "\n")
}

pub fn escape_len(rest: &str) -> usize {
    if let Some(len) = strings::length(rest) {
        return len;
    }
    let bytes = rest.as_bytes();
    if bytes.get(1) != Some(&b'[') {
        return rest.char_indices().nth(2).map_or(rest.len(), |(at, _)| at);
    }
    bytes[2..]
        .iter()
        .position(|b| b.is_ascii_alphabetic() || *b == b'~')
        .map_or(rest.len(), |at| at + 3)
}

#[cfg(test)]
mod tests;
