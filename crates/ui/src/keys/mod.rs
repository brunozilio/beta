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
mod tests {
    use super::*;

    fn keys(bytes: &[u8]) -> Vec<Key> {
        KeyParser::new().feed_whole(bytes)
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
        assert_eq!(parser.feed(b"\x1b"), vec![]);
        assert_eq!(parser.flush(), vec![Key::Escape]);
    }

    #[test]
    fn a_mouse_report_cut_after_its_escape_never_becomes_text() {
        let mut parser = KeyParser::new();
        assert_eq!(parser.feed(b"\x1b[<32;12;6M\x1b"), vec![Key::Drag(5, 11)]);
        assert!(parser.waiting());
        assert_eq!(parser.feed(b"[<32;13;6M"), vec![Key::Drag(5, 12)]);
        assert_eq!(parser.feed(b"\x1b["), vec![]);
        assert_eq!(parser.feed(b"<0;13;6m"), vec![Key::Release(5, 12)]);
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
                Key::KillWord,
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
            vec![
                Key::PageUp,
                Key::PageDown,
                Key::WheelUp(4, 9),
                Key::WheelDown(4, 9)
            ]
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
    fn command_z_and_control_underscore_undo_and_command_shift_z_redoes() {
        assert_eq!(keys(b"\x1b[122;9u\x1f"), vec![Key::Undo, Key::Undo]);
        assert_eq!(keys(b"\x1b[122;10u\x1b[90;10u"), vec![Key::Redo, Key::Redo]);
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
    fn linux_terminals_home_end_and_keypad_enter_in_application_mode() {
        assert_eq!(
            keys(b"\x1bOH\x1bOF\x1bOM\x1b[7~\x1b[8~\x1bOd\x1bOc"),
            vec![
                Key::Home,
                Key::End,
                Key::Enter,
                Key::Home,
                Key::End,
                Key::WordLeft,
                Key::WordRight,
            ]
        );
    }

    #[test]
    fn ctrl_backspace_sent_as_ctrl_h_deletes_a_word() {
        assert_eq!(keys(b"\x08"), vec![Key::KillWord]);
        assert_eq!(keys(b"\x1b\x08"), vec![Key::KillWord]);
    }

    #[test]
    fn kitty_keypad_keys_act_like_their_main_keys() {
        assert_eq!(
            keys(b"\x1b[57399u\x1b[57408u\x1b[57413u\x1b[57414u\x1b[57414;2u"),
            vec![text("0"), text("9"), text("+"), Key::Enter, Key::Newline]
        );
        assert_eq!(
            keys(b"\x1b[57417u\x1b[57418;5u\x1b[57419u\x1b[57426u"),
            vec![Key::Left, Key::WordRight, Key::Up, Key::Delete]
        );
    }

    #[test]
    fn xterm_modify_other_keys_reports_keep_their_meaning() {
        assert_eq!(
            keys(b"\x1b[27;2;13~\x1b[27;5;99~\x1b[27;1;97~"),
            vec![Key::Newline, Key::Interrupt, text("a")]
        );
    }

    #[test]
    fn escapes_read_together_are_each_an_escape() {
        assert_eq!(keys(b"\x1b\x1b"), vec![Key::Escape, Key::Escape]);
        assert_eq!(keys(b"\x1b\x1b[A"), vec![Key::Escape, Key::Up]);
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
    fn shift_tab_and_ctrl_v_are_keys() {
        assert_eq!(keys(b"\x1b[Z"), vec![Key::BackTab]);
        assert_eq!(keys(b"\x1b[9;2u"), vec![Key::BackTab]);
        assert_eq!(keys(b"\x16"), vec![Key::PasteImage]);
        assert_eq!(keys(b"\x1b[118;5u"), vec![Key::PasteImage]);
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

    #[test]
    fn escape_length_covers_a_whole_operating_system_command() {
        assert_eq!(escape_len("\x1b]8;;http://x\x1b\\link"), 15);
        assert_eq!(escape_len("\x1b]0;title\x07text"), 10);
        assert_eq!(escape_len("\x1b]8;;open"), 9);
    }
}
