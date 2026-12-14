use super::{ESC, Key};

const BELL: char = '\x07';
const TERMINATOR: char = '\u{9c}';
const CANCELS: [char; 2] = ['\x18', '\x1a'];
const OPERATING: char = ']';
const BACKGROUND_REPLY: &str = "]11;";
const KEPT: usize = 64;

pub(super) fn opens(rest: &str) -> Option<(char, usize)> {
    let mut chars = rest.chars();
    let kind = match chars.next()? {
        ESC => chars.next().filter(|c| "]PX^_".contains(*c))?,
        '\u{90}' => 'P',
        '\u{98}' => 'X',
        '\u{9d}' => OPERATING,
        '\u{9e}' => '^',
        '\u{9f}' => '_',
        _ => return None,
    };
    Some((kind, 2))
}

pub(super) fn end(rest: &str, kind: char) -> Option<(usize, usize)> {
    let stops = |c: char| {
        c == ESC || c == TERMINATOR || CANCELS.contains(&c) || (kind == OPERATING && c == BELL)
    };
    let at = rest.find(stops)?;
    let after = &rest[at..];
    let stop = match after.chars().next() {
        Some(ESC) if after[1..].starts_with('\\') => 2,
        Some(ESC) | None => 0,
        Some(c) => c.len_utf8(),
    };
    Some((at, at + stop))
}

pub(super) fn length(rest: &str) -> Option<usize> {
    let (kind, opener) = opens(rest)?;
    let body = &rest[opener..];
    Some(opener + end(body, kind).map_or(body.len(), |(_, used)| used))
}

pub(super) fn keep(body: &mut String, more: &str) {
    for c in more.chars() {
        if body.len() >= KEPT {
            return;
        }
        body.push(c);
    }
}

pub(super) fn kind(body: &str) -> char {
    body.chars().next().unwrap_or(OPERATING)
}

pub(super) fn key(body: &str) -> Key {
    body.strip_prefix(BACKGROUND_REPLY)
        .and_then(background)
        .unwrap_or(Key::Unknown)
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
