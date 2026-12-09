const ESC: char = '\x1b';
const PASTE_START: &str = "\x1b[200~";
const PASTE_END: &str = "\x1b[201~";
const BACKGROUND_REPLY: &str = "\x1b]11;";
const SHIFT: u32 = 1;
const ALT: u32 = 2;
const CTRL: u32 = 4;
const SUPER: u32 = 8;
const MODIFIERS: u32 = SHIFT | ALT | CTRL | SUPER;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Key {
    Text(String),
    Paste(String),
    PasteImage,
    Expand,
    BackTab,
    FocusIn,
    FocusOut,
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
    WheelUp,
    WheelDown,
    Press(usize, usize),
    Drag(usize, usize),
    Release(usize, usize),
    KillBefore,
    KillAfter,
    KillWord,
    Escape,
    Background { light: bool },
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
    let open = tail.len() > 2 && tail.starts_with("\x1b[");
    if open && escape_len(tail) == tail.len() && !ends_sequence(tail) {
        tail
    } else {
        ""
    }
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

fn is_control(c: char) -> bool {
    c < ' ' || c == '\x7f'
}

fn control(c: char) -> Key {
    match c {
        '\r' => Key::Enter,
        '\n' => Key::Newline,
        '\t' => Key::Tab,
        '\x7f' | '\x08' => Key::Backspace,
        '\x01' => Key::Home,
        '\x05' => Key::End,
        '\x15' => Key::KillBefore,
        '\x0b' => Key::KillAfter,
        '\x17' => Key::KillWord,
        '\x03' => Key::Interrupt,
        '\x04' => Key::Eof,
        '\x16' => Key::PasteImage,
        '\x0f' => Key::Expand,
        _ => Key::Unknown,
    }
}

pub fn escape_len(rest: &str) -> usize {
    let bytes = rest.as_bytes();
    if bytes.get(1) != Some(&b'[') {
        return rest.char_indices().nth(2).map_or(rest.len(), |(at, _)| at);
    }
    bytes[2..]
        .iter()
        .position(|b| b.is_ascii_alphabetic() || *b == b'~')
        .map_or(rest.len(), |at| at + 3)
}

fn sequence(rest: &str) -> Option<(Key, usize)> {
    let table = [
        ("\x1b[3~", Key::Delete),
        ("\x1b[Z", Key::BackTab),
        ("\x1b[I", Key::FocusIn),
        ("\x1b[O", Key::FocusOut),
        ("\x1b[1~", Key::Home),
        ("\x1b[4~", Key::End),
        ("\x1b[5~", Key::PageUp),
        ("\x1b[6~", Key::PageDown),
        ("\x1b[A", Key::Up),
        ("\x1b[B", Key::Down),
        ("\x1b[C", Key::Right),
        ("\x1b[D", Key::Left),
        ("\x1b[H", Key::Home),
        ("\x1b[F", Key::End),
        ("\x1bOA", Key::Up),
        ("\x1bOB", Key::Down),
        ("\x1bOC", Key::Right),
        ("\x1bOD", Key::Left),
        ("\x1bb", Key::WordLeft),
        ("\x1bf", Key::WordRight),
        ("\x1b\r", Key::Newline),
        ("\x1b\x7f", Key::KillWord),
    ];
    table
        .into_iter()
        .find(|(sequence, _)| rest.starts_with(sequence))
        .map(|(sequence, key)| (key, sequence.len()))
}

fn mouse(rest: &str) -> Option<Key> {
    let body = rest[..escape_len(rest)].strip_prefix("\x1b[<")?;
    let (body, down) = match body.strip_suffix('M') {
        Some(body) => (body, true),
        None => (body.strip_suffix('m')?, false),
    };
    let mut fields = body.split(';').map(|field| field.parse::<usize>().ok());
    let button = fields.next()??;
    let column = fields.next()??.checked_sub(1)?;
    let row = fields.next()??.checked_sub(1)?;
    match (button, down) {
        (64, _) => Some(Key::WheelUp),
        (65, _) => Some(Key::WheelDown),
        (0, true) => Some(Key::Press(row, column)),
        (32, true) => Some(Key::Drag(row, column)),
        (0, false) => Some(Key::Release(row, column)),
        _ => None,
    }
}

fn unicode_key(code: u32, mods: u32) -> Key {
    let letter = char::from_u32(code).filter(|c| !is_control(*c));
    match (code, mods, letter) {
        (27, _, _) => Key::Escape,
        (13, 0, _) => Key::Enter,
        (13, _, _) => Key::Newline,
        (9, SHIFT, _) => Key::BackTab,
        (9, _, _) => Key::Tab,
        (127, 0 | SHIFT, _) => Key::Backspace,
        (127, mods, _) if mods & SUPER != 0 => Key::KillBefore,
        (127, _, _) => Key::KillWord,
        (97..=122, CTRL, _) => control(char::from((code - 96) as u8)),
        (98, ALT, _) => Key::WordLeft,
        (102, ALT, _) => Key::WordRight,
        (_, 0 | SHIFT, Some(c)) => Key::Text(c.to_string()),
        _ => Key::Unknown,
    }
}

fn arrow_key(last: char, mods: u32) -> Key {
    match (last, mods & SUPER != 0, mods & (ALT | CTRL) != 0) {
        ('A', _, _) => Key::Up,
        ('B', _, _) => Key::Down,
        ('D', true, _) | ('H', _, _) => Key::Home,
        ('C', true, _) | ('F', _, _) => Key::End,
        ('D', _, true) => Key::WordLeft,
        ('C', _, true) => Key::WordRight,
        ('D', _, _) => Key::Left,
        ('C', _, _) => Key::Right,
        _ => Key::Unknown,
    }
}

fn tilde_key(code: u32, mods: u32) -> Key {
    match code {
        3 if mods & SUPER != 0 => Key::KillAfter,
        3 => Key::Delete,
        1 | 7 => Key::Home,
        4 | 8 => Key::End,
        5 => Key::PageUp,
        6 => Key::PageDown,
        _ => Key::Unknown,
    }
}

fn modified(rest: &str) -> Option<(Key, usize)> {
    let len = escape_len(rest);
    let body = rest[..len].strip_prefix("\x1b[")?;
    let last = body.chars().next_back()?;
    let mut fields = body[..body.len() - last.len_utf8()]
        .split(';')
        .map(|field| field.split(':').next().and_then(|n| n.parse::<u32>().ok()));
    let code = fields.next()??;
    let mods = fields.next().flatten().unwrap_or(1).saturating_sub(1) & MODIFIERS;
    let key = match last {
        'u' => unicode_key(code, mods),
        '~' => tilde_key(code, mods),
        _ if code == 1 => arrow_key(last, mods),
        _ => return None,
    };
    Some((key, len))
}

fn read_escape(rest: &str) -> (Key, usize) {
    if let Some(known) = sequence(rest) {
        return known;
    }
    if let Some(wheel) = mouse(rest) {
        return (wheel, escape_len(rest));
    }
    if let Some(known) = modified(rest) {
        return known;
    }
    if rest.len() == 1 {
        return (Key::Escape, 1);
    }
    (Key::Unknown, escape_len(rest))
}

fn read_key(rest: &str, first: char) -> (Key, usize) {
    if first == ESC {
        return read_escape(rest);
    }
    if is_control(first) {
        return (control(first), first.len_utf8());
    }
    let end = rest.find(is_control).unwrap_or(rest.len());
    (Key::Text(rest[..end].to_string()), end)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys(bytes: &[u8]) -> Vec<Key> {
        KeyParser::new().feed(bytes)
    }

    fn text(value: &str) -> Key {
        Key::Text(value.to_string())
    }

    #[test]
    fn background_replies_tell_light_from_dark() {
        let light = Key::Background { light: true };
        let dark = Key::Background { light: false };
        assert_eq!(
            keys(b"\x1b]11;rgb:ffff/ffff/ffff\x1b\\a"),
            vec![light, text("a")]
        );
        assert_eq!(keys(b"\x1b]11;rgb:1e1e/1e1e/1e1e\x07"), vec![dark]);
        assert_eq!(keys(b"\x1b]11;junk\x07"), vec![Key::Unknown]);
    }

    #[test]
    fn a_background_reply_split_across_reads_is_one_key() {
        let mut parser = KeyParser::new();
        assert_eq!(parser.feed(b"\x1b]11;rgb:ff"), vec![]);
        assert_eq!(
            parser.feed(b"ff/ffff/ffff\x07"),
            vec![Key::Background { light: true }]
        );
    }

    #[test]
    fn a_sequence_split_across_reads_is_one_key() {
        let mut parser = KeyParser::new();
        assert_eq!(parser.feed(b"a\x1b[<32;10;"), vec![text("a")]);
        assert_eq!(parser.feed(b"5M"), vec![Key::Drag(4, 9)]);
        assert_eq!(parser.feed(b"\x1b"), vec![Key::Escape]);
    }

    #[test]
    fn printable_runs_become_one_text_key() {
        assert_eq!(keys(b"abc"), vec![text("abc")]);
    }

    #[test]
    fn controls_split_text_runs() {
        assert_eq!(keys(b"ab\rcd"), vec![text("ab"), Key::Enter, text("cd")]);
    }

    #[test]
    fn named_control_keys() {
        assert_eq!(
            keys(b"\x03\x04\x7f\x08\t\x01\x05\x15\x0b\x17\n"),
            vec![
                Key::Interrupt,
                Key::Eof,
                Key::Backspace,
                Key::Backspace,
                Key::Tab,
                Key::Home,
                Key::End,
                Key::KillBefore,
                Key::KillAfter,
                Key::KillWord,
                Key::Newline,
            ]
        );
    }

    #[test]
    fn arrow_and_editing_sequences() {
        assert_eq!(
            keys(b"\x1b[A\x1bOB\x1b[C\x1b[D\x1b[3~\x1b[H\x1b[F"),
            vec![
                Key::Up,
                Key::Down,
                Key::Right,
                Key::Left,
                Key::Delete,
                Key::Home,
                Key::End,
            ]
        );
    }

    #[test]
    fn page_keys_and_the_mouse_wheel_scroll() {
        assert_eq!(
            keys(b"\x1b[5~\x1b[6~\x1b[<64;10;5M\x1b[<65;10;5M"),
            vec![Key::PageUp, Key::PageDown, Key::WheelUp, Key::WheelDown]
        );
        assert_eq!(keys(b"\x1b[<2;10;5M\x1b[<35;1;1M"), vec![Key::Unknown; 2]);
    }

    #[test]
    fn left_button_reports_press_drag_and_release_from_zero() {
        assert_eq!(
            keys(b"\x1b[<0;10;5M\x1b[<32;12;6M\x1b[<0;12;6m"),
            vec![Key::Press(4, 9), Key::Drag(5, 11), Key::Release(5, 11)]
        );
    }

    #[test]
    fn extended_keyboard_reports_keep_their_meaning() {
        assert_eq!(
            keys(b"\x1b[27u\x1b[99;5u\x1b[100;5u\x1b[13u\x1b[13;2u\x1b[9u"),
            vec![
                Key::Escape,
                Key::Interrupt,
                Key::Eof,
                Key::Enter,
                Key::Newline,
                Key::Tab,
            ]
        );
        assert_eq!(
            keys(b"\x1b[97u\x1b[65;2u\x1b[233u\x1b[97:65;2;65u"),
            vec![text("a"), text("A"), text("é"), text("a")]
        );
    }

    #[test]
    fn command_option_and_control_edit_by_line_and_word() {
        assert_eq!(
            keys(b"\x1b[127;9u\x1b[127;3u\x1b[127;5u\x1b[127u\x1b[3;9~\x1b[117;5u"),
            vec![
                Key::KillBefore,
                Key::KillWord,
                Key::KillWord,
                Key::Backspace,
                Key::KillAfter,
                Key::KillBefore,
            ]
        );
        assert_eq!(
            keys(b"\x1b[1;9D\x1b[1;9C\x1b[1;3D\x1b[1;5C\x1bb\x1bf\x1b[98;3u\x1b[102;3u"),
            vec![
                Key::Home,
                Key::End,
                Key::WordLeft,
                Key::WordRight,
                Key::WordLeft,
                Key::WordRight,
                Key::WordLeft,
                Key::WordRight,
            ]
        );
        assert_eq!(keys(b"\x1b[1;2A\x1b[1;129D"), vec![Key::Up, Key::Left]);
    }

    #[test]
    fn alt_enter_and_alt_backspace() {
        assert_eq!(keys(b"\x1b\r"), vec![Key::Newline]);
        assert_eq!(keys(b"\x1b\x7f"), vec![Key::KillWord]);
    }

    #[test]
    fn lone_escape_is_escape_and_unknown_sequences_are_skipped_whole() {
        assert_eq!(keys(b"\x1b"), vec![Key::Escape]);
        assert_eq!(keys(b"\x1b[99;9uz"), vec![Key::Unknown, text("z")]);
        assert_eq!(keys(b"\x1b[?1;2cz"), vec![Key::Unknown, text("z")]);
    }

    #[test]
    fn paste_arrives_as_one_text_key_with_newlines_normalised() {
        assert_eq!(
            keys(b"\x1b[200~a\r\nb\rc\x1b[201~"),
            vec![Key::Paste("a\nb\nc".into())]
        );
    }

    #[test]
    fn paste_split_across_reads_is_joined() {
        let mut parser = KeyParser::new();
        let mut all = parser.feed(b"\x1b[200~one ");
        all.extend(parser.feed(b"two\x1b[201~"));
        all.extend(parser.feed(b"x"));
        assert_eq!(all, vec![Key::Paste("one two".into()), text("x")]);
    }

    #[test]
    fn shift_tab_ctrl_v_and_focus_reports_are_keys() {
        assert_eq!(keys(b"\x1b[Z"), vec![Key::BackTab]);
        assert_eq!(keys(b"\x1b[9;2u"), vec![Key::BackTab]);
        assert_eq!(keys(b"\x16"), vec![Key::PasteImage]);
        assert_eq!(keys(b"\x1b[118;5u"), vec![Key::PasteImage]);
        assert_eq!(keys(b"\x1b[I\x1b[O"), vec![Key::FocusIn, Key::FocusOut]);
    }

    #[test]
    fn multibyte_text_split_across_reads_is_kept_whole() {
        let mut parser = KeyParser::new();
        let mut all = parser.feed(&[0xC3]);
        assert!(all.is_empty());
        all.extend(parser.feed(&[0xA9]));
        assert_eq!(all, vec![text("é")]);
    }

    #[test]
    fn invalid_utf8_becomes_a_replacement_character() {
        assert_eq!(keys(&[b'a', 0xFF, b'b']), vec![text("a\u{FFFD}b")]);
    }

    #[test]
    fn escape_length_covers_csi_and_plain_escapes() {
        assert_eq!(escape_len("\x1b[1;31mx"), 7);
        assert_eq!(escape_len("\x1bOxy"), 2);
        assert_eq!(escape_len("\x1b[1"), 3);
    }
}
