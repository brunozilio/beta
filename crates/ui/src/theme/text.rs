use std::ops::Range;

use super::cells::{cell_width, cells};
use super::{ESC, LINK_OFF, LINK_ON, RESET, SELECT_ON};
use crate::keys::escape_len;

pub fn strip(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(c) = rest.chars().next() {
        if c == ESC {
            rest = &rest[escape_len(rest)..];
        } else {
            out.push(c);
            rest = &rest[c.len_utf8()..];
        }
    }
    out
}

pub fn width(text: &str) -> usize {
    cells(&strip(text))
}

pub fn clip(text: &str, max: usize) -> String {
    if width(text) <= max {
        return text.to_string();
    }
    let keep = max.saturating_sub(1);
    let mut out = String::new();
    let mut shown = 0;
    let mut rest = text;
    while let Some(c) = rest.chars().next() {
        if c == ESC && shown < keep {
            let len = escape_len(rest);
            out.push_str(&rest[..len]);
            rest = &rest[len..];
        } else if c != ESC && shown + cell_width(c) <= keep {
            out.push(c);
            shown += cell_width(c);
            rest = &rest[c.len_utf8()..];
        } else {
            break;
        }
    }
    out.push('…');
    if text.contains(ESC) {
        out.push_str(&closing(text));
    }
    out
}

pub(super) fn closing(styles: &str) -> String {
    if styles.contains(LINK_ON) {
        format!("{RESET}{LINK_OFF}")
    } else {
        RESET.to_string()
    }
}

pub fn fit(text: &str, columns: usize) -> String {
    if width(text) > columns {
        clip(&strip(text), columns)
    } else {
        text.to_string()
    }
}

pub fn highlight(line: &str, from: usize, to: usize) -> String {
    let mut out = String::with_capacity(line.len() + 16);
    let mut seen = String::new();
    let mut on = false;
    let mut shown = 0;
    let mut rest = line;
    while let Some(c) = rest.chars().next() {
        let len = if c == ESC {
            escape_len(rest)
        } else {
            c.len_utf8()
        };
        let piece = &rest[..len];
        rest = &rest[len..];
        if c == ESC {
            seen.push_str(piece);
            if !on {
                out.push_str(piece);
            }
            continue;
        }
        let wide = cell_width(c);
        if !on && wide > 0 && shown + wide > from && shown < to {
            out.push_str(SELECT_ON);
            on = true;
        }
        out.push_str(piece);
        shown += wide;
        if on && shown >= to {
            out.push_str(RESET);
            out.push_str(&seen);
            on = false;
        }
    }
    if on {
        out.push_str(RESET);
    }
    out
}

pub fn pad(line: &str, columns: usize) -> String {
    format!("{line}{}", " ".repeat(columns.saturating_sub(width(line))))
}

pub fn spread(left: &str, right: &str, columns: usize) -> String {
    let used = width(left) + width(right);
    if columns > used {
        format!("{left}{}{right}", " ".repeat(columns - used))
    } else {
        left.to_string()
    }
}

pub fn window_around(len: usize, selected: usize, size: usize) -> Range<usize> {
    let wanted = selected as isize - (size / 2) as isize;
    let last = len as isize - size as isize;
    let start = wanted.min(last).max(0) as usize;
    start..(start + size).min(len)
}

#[cfg(test)]
mod tests;
