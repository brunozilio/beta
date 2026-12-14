use super::{ESC, Key, escape_len};

const EIGHT_BIT_CSI: char = '\u{9b}';
const SHIFT: u32 = 1;
const ALT: u32 = 2;
const CTRL: u32 = 4;
const SUPER: u32 = 8;
const MODIFIERS: u32 = SHIFT | ALT | CTRL | SUPER;

fn is_control(c: char) -> bool {
    c < ' ' || ('\x7f'..='\u{9f}').contains(&c)
}

fn control(c: char) -> Key {
    match c {
        '\r' => Key::Enter,
        '\n' => Key::Newline,
        '\t' => Key::Tab,
        '\x7f' => Key::Backspace,
        '\x08' => Key::KillWord,
        '\x01' => Key::Home,
        '\x05' => Key::End,
        '\x15' => Key::KillBefore,
        '\x0b' => Key::KillAfter,
        '\x17' => Key::KillWord,
        '\x03' => Key::Interrupt,
        '\x04' => Key::Eof,
        '\x16' => Key::PasteImage,
        '\x0f' => Key::Expand,
        '\x18' => Key::Remove,
        '\x1f' => Key::Undo,
        _ => Key::Unknown,
    }
}

fn sequence(rest: &str) -> Option<(Key, usize)> {
    let table = [
        ("\x1b[3~", Key::Delete),
        ("\x1b[Z", Key::BackTab),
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
        ("\x1bOH", Key::Home),
        ("\x1bOF", Key::End),
        ("\x1bOM", Key::Enter),
        ("\x1bOd", Key::WordLeft),
        ("\x1bOc", Key::WordRight),
        ("\x1bb", Key::WordLeft),
        ("\x1bf", Key::WordRight),
        ("\x1b\r", Key::Newline),
        ("\x1b\x7f", Key::KillWord),
        ("\x1b\x08", Key::KillWord),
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
        (64, _) => Some(Key::WheelUp(row, column)),
        (65, _) => Some(Key::WheelDown(row, column)),
        (0, true) => Some(Key::Press(row, column)),
        (32, true) => Some(Key::Drag(row, column)),
        (0, false) => Some(Key::Release(row, column)),
        _ => None,
    }
}

fn keypad_key(code: u32, mods: u32) -> Option<Key> {
    let digit = |n: u32| char::from_digit(n, 10).map(|c| Key::Text(c.to_string()));
    let key = match code {
        57399..=57408 => digit(code - 57399)?,
        57409 => Key::Text(".".into()),
        57410 => Key::Text("/".into()),
        57411 => Key::Text("*".into()),
        57412 => Key::Text("-".into()),
        57413 => Key::Text("+".into()),
        57414 => return Some(unicode_key(13, mods)),
        57415 => Key::Text("=".into()),
        57416 => Key::Text(",".into()),
        57417 => return Some(arrow_key('D', mods)),
        57418 => return Some(arrow_key('C', mods)),
        57419 => Key::Up,
        57420 => Key::Down,
        57421 => Key::PageUp,
        57422 => Key::PageDown,
        57423 => Key::Home,
        57424 => Key::End,
        57426 => return Some(tilde_key(3, mods)),
        _ => return None,
    };
    Some(key)
}

fn history_key(code: u32, mods: u32) -> Option<Key> {
    match (code, mods) {
        (122, SUPER) => Some(Key::Undo),
        (122 | 90, m) if m == SUPER | SHIFT => Some(Key::Redo),
        _ => None,
    }
}

fn unicode_key(code: u32, mods: u32) -> Key {
    if let Some(key) = keypad_key(code, mods).or_else(|| history_key(code, mods)) {
        return key;
    }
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
        (8, _, _) => Key::KillWord,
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
        '~' if code == 27 => unicode_key(fields.next()??, mods),
        'u' => unicode_key(code, mods),
        '~' => tilde_key(code, mods),
        _ if code == 1 => arrow_key(last, mods),
        _ => return None,
    };
    Some((key, len))
}

fn read_escape(rest: &str) -> (Key, usize) {
    if rest.len() == 1 || rest[1..].starts_with(ESC) {
        return (Key::Escape, 1);
    }
    if let Some(known) = sequence(rest) {
        return known;
    }
    if let Some(wheel) = mouse(rest) {
        return (wheel, escape_len(rest));
    }
    if let Some(known) = modified(rest) {
        return known;
    }
    (Key::Unknown, escape_len(rest))
}

fn eight_bit_len(rest: &str) -> usize {
    let body = &rest[EIGHT_BIT_CSI.len_utf8()..];
    let end = body.find(|c: char| c.is_ascii_alphabetic() || c == '~');
    EIGHT_BIT_CSI.len_utf8() + end.map_or(body.len(), |at| at + 1)
}

pub(super) fn read_key(rest: &str, first: char) -> (Key, usize) {
    if first == ESC {
        return read_escape(rest);
    }
    if first == EIGHT_BIT_CSI {
        return (Key::Unknown, eight_bit_len(rest));
    }
    if is_control(first) {
        return (control(first), first.len_utf8());
    }
    let end = rest.find(is_control).unwrap_or(rest.len());
    (Key::Text(rest[..end].to_string()), end)
}
