use crate::threads::model::Thread;

const HEAD: &str = "diff --git ";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Changed {
    pub path: String,
    pub side: &'static str,
    pub line: u64,
    pub text: String,
}

fn named(line: &str) -> String {
    match line.find(" b/") {
        Some(at) => line[at + 3..].to_string(),
        None => line.get(HEAD.len()..).unwrap_or("").to_string(),
    }
}

fn starts(line: &str) -> Option<(u64, u64)> {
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
            self.path = Some(named(line));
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

fn moved(lines: &[Changed], thread: &Thread) -> Option<u64> {
    if thread.code.trim().is_empty() {
        return None;
    }
    let same = lines.iter().filter(|each| {
        each.path == thread.path && each.side == thread.side && each.text == thread.code
    });
    let nearest = same.min_by_key(|each| each.line.abs_diff(thread.line));
    nearest.map(|each| each.line)
}

pub fn anchored(threads: &mut [Thread], diff: &str) -> bool {
    let lines = changed(diff);
    let mut any = false;
    for thread in threads.iter_mut() {
        let here = find(&lines, &thread.path, &thread.side, thread.line);
        let (line, outdated) = match here.filter(|each| each.text == thread.code) {
            Some(_) => (thread.line, false),
            None => moved(&lines, thread).map_or((thread.line, true), |line| (line, false)),
        };
        if (line, outdated) != (thread.line, thread.outdated) {
            (thread.line, thread.outdated) = (line, outdated);
            any = true;
        }
    }
    any
}

#[cfg(test)]
mod tests;
