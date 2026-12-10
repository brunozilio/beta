use super::scan::{closing, run};
use super::{Dialect, Kind, Lang, Span, State};

const RAW_CLOSERS: [&str; 4] = ["\"", "\"#", "\"##", "\"###"];

pub(super) fn special(
    lang: &Lang,
    line: &str,
    at: usize,
    state: &mut State,
    out: &mut Vec<Span>,
) -> Option<usize> {
    let rest = &line[at..];
    let c = rest.chars().next()?;
    match lang.dialect {
        Dialect::Rust if c == '\'' => Some(quote_or_lifetime(line, at, out)),
        Dialect::Rust if c == '#' => attribute(line, at, out),
        Dialect::Rust if c == 'r' || c == 'b' => raw_string(line, at, state, out),
        Dialect::Markup if c == '<' => tag(line, at, out),
        _ if c == '@' => annotation(line, at, out),
        _ => None,
    }
}

fn raw_string(line: &str, at: usize, state: &mut State, out: &mut Vec<Span>) -> Option<usize> {
    let rest = &line[at..];
    let after_b = rest.strip_prefix('b').unwrap_or(rest);
    let hashes_on = after_b.strip_prefix('r')?;
    let hashes = hashes_on.len() - hashes_on.trim_start_matches('#').len();
    let body = hashes_on[hashes..].strip_prefix('"')?;
    let close = RAW_CLOSERS.get(hashes)?;
    let open_end = line.len() - body.len();
    let end = closing(line, open_end, close, false);
    out.push((at..end.unwrap_or(line.len()), Kind::String));
    if end.is_none() {
        *state = State {
            close: Some(close),
            comment: false,
            raw: true,
        };
    }
    Some(end.unwrap_or(line.len()))
}

fn attribute(line: &str, at: usize, out: &mut Vec<Span>) -> Option<usize> {
    let rest = &line[at..];
    let open = if rest.starts_with("#![") { 3 } else { 2 };
    if !rest.starts_with("#[") && open == 2 {
        return None;
    }
    let mut depth = 0usize;
    let mut end = line.len();
    for (offset, c) in rest.char_indices().skip(open - 1) {
        match c {
            '[' => depth += 1,
            ']' if depth <= 1 => {
                end = at + offset + 1;
                break;
            }
            ']' => depth -= 1,
            _ => {}
        }
    }
    out.push((at..end, Kind::Constant));
    Some(end)
}

fn tag(line: &str, at: usize, out: &mut Vec<Span>) -> Option<usize> {
    let rest = &line[at + 1..];
    let start = at + 1 + usize::from(rest.starts_with('/'));
    let name = run(&line[start..], |c| {
        c.is_alphanumeric() || matches!(c, '-' | ':' | '.')
    });
    let first = line[start..].chars().next()?;
    if name == 0 || !first.is_alphabetic() {
        return None;
    }
    out.push((start..start + name, Kind::Keyword));
    Some(start + name)
}

fn annotation(line: &str, at: usize, out: &mut Vec<Span>) -> Option<usize> {
    let rest = &line[at + 1..];
    if !rest.chars().next()?.is_alphabetic() {
        return None;
    }
    let end = at + 1 + run(rest, |c| c.is_alphanumeric() || c == '_' || c == '.');
    out.push((at..end, Kind::Constant));
    Some(end)
}

fn quote_or_lifetime(line: &str, at: usize, out: &mut Vec<Span>) -> usize {
    let rest = &line[at..];
    let mut chars = rest.chars().skip(1);
    let first = chars.next();
    let char_literal = first == Some('\\') || chars.next() == Some('\'');
    if char_literal {
        let end = closing(line, at + 1, "'", true).unwrap_or(line.len());
        out.push((at..end, Kind::String));
        return end;
    }
    let end = at + 1 + run(&rest[1..], |c| c.is_alphanumeric() || c == '_');
    out.push((at..end, Kind::Type));
    end
}
