mod decode;
mod encode;

use decode::read_key;
pub use encode::encode;

const ESC: char = '\x1b';
const PASTE_START: &str = "\x1b[200~";
const PASTE_END: &str = "\x1b[201~";
const BACKGROUND_REPLY: &str = "\x1b]11;";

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
}

impl KeyParser {
    pub fn new() -> KeyParser {
        KeyParser::default()
    }

    pub fn feed(&mut self, bytes: &[u8]) -> Vec<Key> {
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
        !self.pending.is_empty()
    }

    pub fn flush(&mut self) -> Vec<Key> {
        let text = take_text(&mut self.pending);
        let mut keys = Vec::new();
        self.parse(&text, &mut keys);
        keys
    }

    pub fn feed_whole(&mut self, bytes: &[u8]) -> Vec<Key> {
        let mut keys = self.feed(bytes);
        keys.extend(self.flush());
        keys
    }

    fn parse(&mut self, mut rest: &str, keys: &mut Vec<Key>) {
        while let Some(first) = rest.chars().next() {
            if self.paste.is_some() {
                rest = self.take_paste(rest, keys);
            } else if let Some(after) = rest.strip_prefix(PASTE_START) {
                self.paste = Some(String::new());
                rest = after;
            } else if opens_reply(rest) {
                let Some((key, used)) = reply(rest) else {
                    self.pending.splice(..0, rest.bytes());
                    return;
                };
                keys.push(key);
                rest = &rest[used..];
            } else {
                let (key, used) = read_key(rest, first);
                keys.push(key);
                rest = &rest[used..];
            }
        }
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

fn opens_reply(rest: &str) -> bool {
    rest.starts_with(BACKGROUND_REPLY) || (rest.len() > 2 && BACKGROUND_REPLY.starts_with(rest))
}

fn reply(rest: &str) -> Option<(Key, usize)> {
    let body = rest.get(BACKGROUND_REPLY.len()..)?;
    let end = body.find(['\x07', '\x1b'])?;
    let stop = if body[end..].starts_with('\x07') {
        1
    } else {
        2
    };
    if body.len() < end + stop {
        return None;
    }
    let key = background(&body[..end]).unwrap_or(Key::Unknown);
    Some((key, BACKGROUND_REPLY.len() + end + stop))
}

fn background(body: &str) -> Option<Key> {
    let mut parts = body.strip_prefix("rgb:")?.split('/').map(|part| {
        let hex = part.get(..2).unwrap_or(part);
        u32::from_str_radix(hex, 16).ok()
    });
    let (red, green, blue) = (parts.next()??, parts.next()??, parts.next()??);
    let luma = 299 * red + 587 * green + 114 * blue;
    Some(Key::Background {
        light: luma > 128_000,
    })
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
    let bytes = rest.as_bytes();
    if bytes.get(1) == Some(&b']') {
        return osc_len(rest);
    }
    if bytes.get(1) != Some(&b'[') {
        return rest.char_indices().nth(2).map_or(rest.len(), |(at, _)| at);
    }
    bytes[2..]
        .iter()
        .position(|b| b.is_ascii_alphabetic() || *b == b'~')
        .map_or(rest.len(), |at| at + 3)
}

fn osc_len(rest: &str) -> usize {
    let Some(at) = rest[2..].find(['\x07', ESC]).map(|at| at + 2) else {
        return rest.len();
    };
    let stop = if rest[at..].starts_with(ESC) { 2 } else { 1 };
    (at + stop).min(rest.len())
}

#[cfg(test)]
mod tests;
