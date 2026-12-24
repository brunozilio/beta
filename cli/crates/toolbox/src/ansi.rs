use std::str::Chars;

const ESC: char = '\u{1b}';
const BEL: char = '\u{7}';
const PICTURES: u32 = 0x2400;
const DELETE_PICTURE: char = '\u{2421}';
const OTHER: char = '\u{FFFD}';

pub fn strip(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if c == ESC {
            skip_sequence(&mut chars);
        } else {
            out.push(c);
        }
    }
    out
}

fn seen(c: char) -> char {
    match u32::from(c) {
        0x09 | 0x0A => c,
        code @ 0..=0x1F => char::from_u32(PICTURES + code).unwrap_or(OTHER),
        0x7F => DELETE_PICTURE,
        0x80..=0x9F | 0x200B..=0x200F | 0x202A..=0x202E | 0x2060..=0x2069 | 0xFEFF => OTHER,
        _ => c,
    }
}

pub fn harmless(untrusted: &str) -> String {
    untrusted.chars().map(seen).collect()
}

pub fn as_shown(text: &str) -> String {
    strip(text)
        .split('\n')
        .map(|line| {
            let line = line.strip_suffix('\r').unwrap_or(line);
            line.rsplit('\r').next().unwrap_or(line)
        })
        .collect::<Vec<_>>()
        .join("\n")
}

pub(crate) fn skip_sequence(chars: &mut Chars) {
    match chars.next() {
        Some('[') => skip_through(chars, |c| ('\u{40}'..='\u{7e}').contains(&c)),
        Some(']' | 'P' | 'X' | '^' | '_') => skip_string(chars),
        Some(c) if ('\u{20}'..='\u{2f}').contains(&c) => {
            skip_through(chars, |c| ('\u{30}'..='\u{7e}').contains(&c));
        }
        _ => {}
    }
}

fn skip_through(chars: &mut Chars, is_end: impl Fn(char) -> bool) {
    for c in chars.by_ref() {
        if is_end(c) {
            return;
        }
    }
}

fn skip_string(chars: &mut Chars) {
    while let Some(c) = chars.next() {
        if c == BEL {
            return;
        }
        if c == ESC {
            chars.next();
            return;
        }
    }
}

#[cfg(test)]
mod tests;
