use super::cells::fitting;
use super::text::{closing, strip, width};
use super::{BULLET, ESC};
use crate::keys::escape_len;

pub fn wrap(text: &str, columns: usize) -> Vec<String> {
    let columns = columns.max(1);
    let chars: Vec<char> = text.chars().collect();
    let mut lines = Vec::new();
    let mut start = 0;
    loop {
        let fit = fitting(chars[start..].iter().copied(), columns);
        if start + fit >= chars.len() {
            break;
        }
        let cut = (1..=fit)
            .rev()
            .find(|&k| chars[start + k] == ' ')
            .unwrap_or(fit);
        lines.push(chars[start..start + cut].iter().collect());
        start += cut;
        if chars.get(start) == Some(&' ') {
            start += 1;
        }
    }
    lines.push(chars[start..].iter().collect());
    lines
}

pub fn hang(text: &str, columns: usize) -> Vec<String> {
    let indent = hang_indent(text).min(columns / 2);
    let rows = folded(text, columns, indent);
    if rows.len() < 2 {
        return rows;
    }
    let pad = " ".repeat(indent);
    let rest = without_lead_space(&rows[1..].concat());
    let mut out = vec![rows[0].clone()];
    out.extend(
        fold(&rest, columns - indent)
            .into_iter()
            .map(|row| format!("{pad}{row}")),
    );
    out
}

fn without_lead_space(text: &str) -> String {
    let mut styles = String::new();
    let mut rest = text;
    while rest.starts_with(ESC) {
        let len = escape_len(rest);
        styles.push_str(&rest[..len]);
        rest = &rest[len..];
    }
    format!("{styles}{}", rest.trim_start_matches(' '))
}

fn hang_indent(text: &str) -> usize {
    let plain = strip(text);
    let body = plain.trim_start_matches(' ');
    let lead = plain.len() - body.len();
    match body.strip_prefix(BULLET) {
        Some(after) => lead + 1 + after.len() - after.trim_start_matches(' ').len(),
        None => lead,
    }
}

pub fn cut(shown: &[char], columns: usize) -> usize {
    cut_after(shown, columns, 0)
}

fn cut_after(shown: &[char], columns: usize, keep: usize) -> usize {
    let limit = fitting(shown.iter().copied(), columns.max(1));
    let space = |at: usize| shown[at] == ' ';
    let first = shown.iter().position(|c| *c != ' ').unwrap_or(shown.len());
    (first.max(keep) + 1..=limit.min(shown.len().saturating_sub(1)))
        .rev()
        .find(|&k| space(k - 1) && !space(k))
        .unwrap_or(limit)
}

pub fn fold(text: &str, columns: usize) -> Vec<String> {
    folded(text, columns, 0)
}

fn folded(text: &str, columns: usize, keep: usize) -> Vec<String> {
    let columns = columns.max(1);
    if width(text) <= columns {
        return vec![text.to_string()];
    }
    let mut starts = breaks(&shown_chars(text), columns, keep).into_iter();
    let mut next = starts.next();
    let mut rows = Vec::new();
    let mut styles = String::new();
    let mut row = String::new();
    let mut shown = 0;
    let mut rest = text;
    while let Some(c) = rest.chars().next() {
        let len = if c == ESC {
            escape_len(rest)
        } else {
            c.len_utf8()
        };
        if c == ESC {
            styles.push_str(&rest[..len]);
        } else if next == Some(shown) {
            row.push_str(&closing(&styles));
            rows.push(std::mem::replace(&mut row, styles.clone()));
            next = starts.next();
        }
        shown += usize::from(c != ESC);
        row.push_str(&rest[..len]);
        rest = &rest[len..];
    }
    rows.push(row);
    rows
}

fn shown_chars(text: &str) -> Vec<char> {
    let mut shown = Vec::new();
    let mut rest = text;
    while let Some(c) = rest.chars().next() {
        let len = if c == ESC {
            escape_len(rest)
        } else {
            shown.push(c);
            c.len_utf8()
        };
        rest = &rest[len..];
    }
    shown
}

fn breaks(shown: &[char], columns: usize, keep: usize) -> Vec<usize> {
    let mut starts = Vec::new();
    let mut start = 0;
    while fitting(shown[start..].iter().copied(), columns) < shown.len() - start {
        let keep = if start == 0 { keep } else { 0 };
        start += cut_after(&shown[start..], columns, keep);
        starts.push(start);
    }
    starts
}

#[cfg(test)]
mod tests;
