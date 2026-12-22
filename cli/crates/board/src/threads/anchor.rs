use crate::threads::model::Thread;

pub const HEAD: &str = "diff --git ";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Changed {
    pub path: String,
    pub side: &'static str,
    pub line: u64,
    pub text: String,
}

pub fn path_of(line: &str) -> String {
    match line.find(" b/") {
        Some(at) => line[at + 3..].to_string(),
        None => line.get(HEAD.len()..).unwrap_or("").to_string(),
    }
}

pub fn starts(line: &str) -> Option<(u64, u64)> {
    let rest = line.strip_prefix("@@ -")?;
    let (old, rest) = rest.split_once(" +")?;
    let new = rest.split(' ').next()?;
    let first = |range: &str| range.split(',').next()?.parse().ok();
    Some((first(old)?, first(new)?))
}

struct Reading {
    path: Option<String>,
    at: Option<(u64, u64)>,
}

impl Reading {
    fn read(&mut self, line: &str, found: &mut Vec<Changed>) {
        if line.starts_with(HEAD) {
            self.path = Some(path_of(line));
            self.at = None;
            return;
        }
        if let Some(at) = starts(line) {
            self.at = Some(at);
            return;
        }
        let (Some(path), Some((old, new))) = (&self.path, self.at.as_mut()) else {
            return;
        };
        let mut push = |side, line: u64, text: &str| {
            let (path, text) = (path.clone(), text.to_string());
            found.push(Changed {
                path,
                side,
                line,
                text,
            });
        };
        if let Some(text) = line.strip_prefix('+') {
            push("new", *new, text);
            *new += 1;
        } else if let Some(text) = line.strip_prefix('-') {
            push("old", *old, text);
            *old += 1;
        } else if line.starts_with(' ') || line.is_empty() {
            *old += 1;
            *new += 1;
        }
    }
}

pub fn changed(diff: &str) -> Vec<Changed> {
    let mut reading = Reading {
        path: None,
        at: None,
    };
    let mut found = Vec::new();
    for line in diff.lines() {
        reading.read(line, &mut found);
    }
    found
}

pub fn find<'a>(lines: &'a [Changed], path: &str, side: &str, line: u64) -> Option<&'a Changed> {
    lines
        .iter()
        .find(|each| each.path == path && each.side == side && each.line == line)
}

pub fn matched(
    lines: &[Changed],
    (path, side, code): (&str, &str, &str),
    line: u64,
) -> Option<u64> {
    if find(lines, path, side, line).is_some_and(|each| each.text == code) {
        return Some(line);
    }
    if code.trim().is_empty() {
        return None;
    }
    let same = lines
        .iter()
        .filter(|each| each.path == path && each.side == side && each.text == code);
    let nearest = same.min_by_key(|each| each.line.abs_diff(line));
    nearest.map(|each| each.line)
}

pub fn anchored(threads: &mut [Thread], diff: &str) -> bool {
    let lines = changed(diff);
    let mut any = false;
    for thread in threads.iter_mut() {
        let place = (&*thread.path, &*thread.side, &*thread.code);
        let now = matched(&lines, place, thread.line);
        let (line, outdated) = (now.unwrap_or(thread.line), now.is_none());
        if (line, outdated) != (thread.line, thread.outdated) {
            (thread.line, thread.outdated) = (line, outdated);
            any = true;
        }
    }
    any
}

#[cfg(test)]
mod tests;
