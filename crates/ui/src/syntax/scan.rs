use std::ops::Range;

use super::dialect::special;
use super::{Dialect, Kind, Lang, Span, State};

pub fn spans(lang: &Lang, line: &str, state: &mut State) -> Vec<Span> {
    let mut out = Vec::new();
    let mut at = resume(line, state, &mut out);
    while at < line.len() {
        at = token(lang, line, at, state, &mut out);
    }
    out
}

fn resume(line: &str, state: &mut State, out: &mut Vec<Span>) -> usize {
    let Some(close) = state.close else {
        return 0;
    };
    let kind = if state.comment {
        Kind::Comment
    } else {
        Kind::String
    };
    let end = closing(line, 0, close, !state.comment && !state.raw);
    out.push((0..end.unwrap_or(line.len()), kind));
    match end {
        Some(end) => {
            *state = State::default();
            end
        }
        None => line.len(),
    }
}

fn token(lang: &Lang, line: &str, at: usize, state: &mut State, out: &mut Vec<Span>) -> usize {
    let rest = &line[at..];
    let Some(c) = rest.chars().next() else {
        return line.len();
    };
    if lang.line_comments.iter().any(|mark| rest.starts_with(mark)) {
        out.push((at..line.len(), Kind::Comment));
        return line.len();
    }
    if let Some((open, close)) = lang.block.filter(|(open, _)| rest.starts_with(open)) {
        return delimited(
            line,
            at..at + open.len(),
            close,
            Kind::Comment,
            true,
            state,
            out,
        );
    }
    if let Some(end) = special(lang, line, at, state, out) {
        return end;
    }
    if let Some(quote) = lang.quotes.iter().find(|quote| rest.starts_with(*quote)) {
        let spans_lines = lang.multiline.contains(quote);
        let open = at..at + quote.len();
        let end = delimited(line, open, quote, Kind::String, spans_lines, state, out);
        let key = lang.dialect == Dialect::Keys && line[end..].trim_start().starts_with(':');
        if let Some(last) = out.last_mut().filter(|_| key) {
            last.1 = Kind::Function;
        }
        return end;
    }
    if c.is_ascii_digit() {
        let end = at + run(rest, |c| c.is_ascii_alphanumeric() || c == '_' || c == '.');
        out.push((at..end, Kind::Number));
        return end;
    }
    if c.is_alphabetic() || c == '_' || c == '$' {
        return word(lang, line, at, out);
    }
    at + c.len_utf8()
}

fn delimited(
    line: &str,
    open: Range<usize>,
    close: &'static str,
    kind: Kind,
    spans_lines: bool,
    state: &mut State,
    out: &mut Vec<Span>,
) -> usize {
    let end = closing(line, open.end, close, kind == Kind::String);
    let stop = end.unwrap_or(line.len());
    out.push((open.start..stop, kind));
    if end.is_none() && spans_lines {
        *state = State {
            close: Some(close),
            comment: kind == Kind::Comment,
            raw: false,
        };
    }
    end.unwrap_or(line.len())
}

pub(super) fn closing(line: &str, from: usize, close: &str, escapes: bool) -> Option<usize> {
    let mut at = from;
    while at < line.len() {
        let rest = &line[at..];
        if rest.starts_with(close) {
            return Some(at + close.len());
        }
        let skip = if escapes && rest.starts_with('\\') {
            2
        } else {
            1
        };
        at += rest.chars().take(skip).map(char::len_utf8).sum::<usize>();
    }
    None
}

fn word(lang: &Lang, line: &str, at: usize, out: &mut Vec<Span>) -> usize {
    let rest = &line[at..];
    let end = at + run(rest, |c| c.is_alphanumeric() || c == '_' || c == '$');
    let name = &line[at..end];
    let after = line[end..].trim_start();
    if let Some(kind) = classify(lang, name, after, &line[end..]) {
        out.push((at..end, kind));
    }
    end
}

fn classify(lang: &Lang, name: &str, after: &str, next: &str) -> Option<Kind> {
    let listed = |list: &[&str]| {
        list.iter().any(|item| match lang.any_case {
            true => item.eq_ignore_ascii_case(name),
            false => *item == name,
        })
    };
    let first = name.chars().next()?;
    let upper = name
        .chars()
        .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_');
    let key = (after.starts_with(':') && !after.starts_with("::")) || after.starts_with('=');
    if lang.dialect == Dialect::Markup {
        return after.starts_with('=').then_some(Kind::Function);
    }
    if lang.dialect == Dialect::Keys && key && !after.starts_with("==") {
        return Some(Kind::Function);
    }
    if listed(lang.keywords) {
        Some(Kind::Keyword)
    } else if lang.dialect == Dialect::Rust && next.starts_with('!') && !next.starts_with("!=") {
        Some(Kind::Constant)
    } else if after.starts_with('(') {
        Some(Kind::Function)
    } else if upper && name.chars().count() > 1 && first.is_ascii_uppercase() {
        Some(Kind::Constant)
    } else if first.is_uppercase() || listed(lang.types) {
        Some(Kind::Type)
    } else {
        None
    }
}

pub(super) fn run(text: &str, keep: impl Fn(char) -> bool) -> usize {
    text.chars()
        .take_while(|c| keep(*c))
        .map(char::len_utf8)
        .sum()
}
