use crate::editor::MenuEntry;
use crate::theme::cell_width;
use json::Value;

const ESC: char = '\x1b';
const TAB: &str = "    ";
const OTHER: char = '\u{FFFD}';
const PICTURES: u32 = 0x2400;
const DELETE_PICTURE: char = '\u{2421}';
const JOINER: char = '\u{200D}';
const EMOJI_SELECTOR: char = '\u{FE0F}';
const LINK: &str = "\x1b]8;";
const COLOUR_SPACES: [&str; 3] = ["38", "48", "58"];
const CONCEAL: &str = "8";

pub fn text(untrusted: &str) -> String {
    cleaned(untrusted, false)
}

pub fn styled(drawn: &str) -> String {
    cleaned(drawn, true)
}

pub fn row(drawn: &str) -> String {
    match drawn.contains('\n') {
        true => styled(&drawn.replace('\n', "\u{240A}")),
        false => styled(drawn),
    }
}

pub fn entries(untrusted: Vec<MenuEntry>) -> Vec<MenuEntry> {
    let entry = |each: MenuEntry| MenuEntry {
        name: text(&each.name),
        description: text(&each.description),
    };
    untrusted.into_iter().map(entry).collect()
}

pub fn value(untrusted: &Value) -> Value {
    match untrusted {
        Value::String(each) => Value::String(text(each)),
        Value::Array(items) => Value::Array(items.iter().map(value).collect()),
        Value::Object(fields) => Value::Object(
            fields
                .iter()
                .map(|(key, each)| (text(key), value(each)))
                .collect(),
        ),
        other => other.clone(),
    }
}

pub fn glyph(c: char) -> char {
    match u32::from(c) {
        code @ 0..=0x1F => char::from_u32(PICTURES + code).unwrap_or(OTHER),
        0x7F => DELETE_PICTURE,
        0x80..=0x9F | 0x200B..=0x200F | 0x202A..=0x202E | 0x2060..=0x2069 | 0xFEFF => OTHER,
        _ => c,
    }
}

fn cleaned(input: &str, styles: bool) -> String {
    if !input.chars().any(|c| glyph(c) != c) {
        return input.to_string();
    }
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(c) = rest.chars().next() {
        let kept = if styles && c == ESC {
            style_len(rest)
        } else {
            0
        };
        if kept > 0 {
            out.push_str(&rest[..kept]);
            rest = &rest[kept..];
            continue;
        }
        rest = &rest[c.len_utf8()..];
        match c {
            '\n' => out.push('\n'),
            '\t' => out.push_str(TAB),
            '\r' if rest.starts_with('\n') => {}
            JOINER if joins(&out, rest) => out.push(JOINER),
            other => out.push(glyph(other)),
        }
    }
    out
}

fn joins(before: &str, after: &str) -> bool {
    let pictured = |c: char| cell_width(c) == 2 || c == EMOJI_SELECTOR;
    before.chars().next_back().is_some_and(pictured)
        && after.chars().next().is_some_and(|c| cell_width(c) == 2)
}

fn style_len(rest: &str) -> usize {
    colour_len(rest).or_else(|| link_len(rest)).unwrap_or(0)
}

fn colour_len(rest: &str) -> Option<usize> {
    let body = rest.strip_prefix("\x1b[")?;
    let end = body.find(|c: char| !c.is_ascii_digit() && c != ';' && c != ':')?;
    let shown = body[end..].starts_with('m') && !conceals(&body[..end]);
    shown.then_some(end + 3)
}

fn conceals(codes: &str) -> bool {
    let mut codes = codes.split(';');
    while let Some(code) = codes.next() {
        if code.trim_start_matches('0') == CONCEAL {
            return true;
        }
        if COLOUR_SPACES.contains(&code) {
            let parts = match codes.next() {
                Some("5") => 1,
                Some("2") => 3,
                _ => 0,
            };
            codes.by_ref().take(parts).for_each(drop);
        }
    }
    false
}

fn link_len(rest: &str) -> Option<usize> {
    let body = rest.strip_prefix(LINK)?;
    let end = body.find(|c: char| glyph(c) != c)?;
    let stop = ["\x1b\\", "\x07"]
        .into_iter()
        .find(|stop| body[end..].starts_with(stop))?;
    Some(LINK.len() + end + stop.len())
}

#[cfg(test)]
mod tests;
