use crate::threads::{HEAD, path_of, starts};

const FILE: usize = 60_000;
const ALL: usize = 300_000;
const KEPT: [&str; 4] = ["new", "deleted", "rename", "Binary"];

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Shown {
    pub text: String,
    pub skipped: Vec<String>,
}

fn numbered(line: &str, (old, new): &mut (u64, u64)) -> Option<String> {
    let mark = line.chars().next().unwrap_or(' ');
    let number = match mark {
        '-' => *old,
        '+' | ' ' => *new,
        _ => return None,
    };
    if mark != '+' {
        *old += 1;
    }
    if mark != '-' {
        *new += 1;
    }
    let code = line.get(1..).unwrap_or("");
    Some(format!("{mark}{number:>5} | {code}\n"))
}

fn files(diff: &str) -> Vec<(String, String)> {
    let mut found: Vec<(String, String)> = Vec::new();
    let mut at = None;
    for line in diff.lines() {
        if line.starts_with(HEAD) {
            let path = path_of(line);
            found.push((path.clone(), format!("=== {path}\n")));
            at = None;
            continue;
        }
        let Some((_, text)) = found.last_mut() else {
            continue;
        };
        if let Some(from) = starts(line) {
            at = Some(from);
            text.push_str("@@\n");
        } else if let Some(at) = at.as_mut() {
            text.extend(numbered(line, at));
        } else if KEPT.iter().any(|kept| line.starts_with(kept)) {
            text.push_str(line);
            text.push('\n');
        }
    }
    found
}

pub fn shown(diff: &str) -> Shown {
    let mut whole = Shown::default();
    for (path, text) in files(diff) {
        if text.len() > FILE || whole.text.len() + text.len() > ALL {
            whole.skipped.push(path);
            continue;
        }
        whole.text.push_str(&text);
        whole.text.push('\n');
    }
    whole
}

#[cfg(test)]
mod tests;
