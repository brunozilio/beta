use crate::threads::{HEAD, path_of, starts};

const ALL: usize = 300_000;
const LINE: usize = 20_000;
const MOVED: &str = "rename from ";
const KEPT: [&str; 4] = ["new", "deleted", "rename", "Binary"];

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Part {
    pub text: String,
    pub files: Vec<String>,
}

struct Shown {
    path: String,
    lines: Vec<String>,
}

fn pieces(mark: char, number: u64, code: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut rest = code;
    loop {
        let end = rest
            .char_indices()
            .nth(LINE)
            .map_or(rest.len(), |(at, _)| at);
        found.push(format!("{mark}{number:>5} | {}\n", &rest[..end]));
        rest = &rest[end..];
        if rest.is_empty() {
            return found;
        }
    }
}

fn numbered(line: &str, (old, new): &mut (u64, u64)) -> Vec<String> {
    let mark = line.chars().next().unwrap_or(' ');
    let number = match mark {
        '-' => *old,
        '+' | ' ' => *new,
        _ => return Vec::new(),
    };
    if mark != '+' {
        *old += 1;
    }
    if mark != '-' {
        *new += 1;
    }
    pieces(mark, number, line.get(1..).unwrap_or(""))
}

fn files(diff: &str) -> Vec<Shown> {
    let mut found: Vec<Shown> = Vec::new();
    let mut at = None;
    for line in diff.lines() {
        if line.starts_with(HEAD) {
            found.push(Shown {
                path: path_of(line),
                lines: Vec::new(),
            });
            at = None;
            continue;
        }
        let Some(Shown { lines, .. }) = found.last_mut() else {
            continue;
        };
        if let Some(from) = starts(line) {
            at = Some(from);
            lines.push("@@\n".to_string());
        } else if let Some(at) = at.as_mut() {
            lines.extend(numbered(line, at));
        } else if KEPT.iter().any(|kept| line.starts_with(kept)) {
            lines.push(format!("{line}\n"));
        }
    }
    found
}

pub fn moved(diff: &str) -> Vec<String> {
    let from = diff.lines().filter_map(|line| line.strip_prefix(MOVED));
    from.map(str::to_string).collect()
}

fn last(parts: &mut Vec<Part>, room: usize) -> &mut Part {
    let full = parts.last().is_none_or(|part| part.text.len() + room > ALL);
    if full {
        parts.push(Part::default());
    }
    let at = parts.len() - 1;
    &mut parts[at]
}

pub fn parts(diff: &str) -> Vec<Part> {
    let mut parts: Vec<Part> = Vec::new();
    for Shown { path, lines } in files(diff) {
        let head = format!("=== {path}\n");
        let long: usize = lines.iter().map(String::len).sum();
        let mut part = last(&mut parts, (head.len() + long + 1).min(ALL));
        part.text.push_str(&head);
        part.files.push(path.clone());
        for line in lines {
            if part.text.len() + line.len() + 1 > ALL {
                part = last(&mut parts, ALL);
                part.text.push_str(&head);
                part.files.push(path.clone());
            }
            part.text.push_str(&line);
        }
        part.text.push('\n');
    }
    parts
}

#[cfg(test)]
mod tests;
