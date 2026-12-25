use crate::apart::Apart;
use crate::git::{SHUT, lines, quiet};
use crate::machine::Programs;
use crate::threads::HEAD;
use std::collections::{BTreeMap, HashSet};
use std::path::Path;
use std::sync::{Mutex, PoisonError};

const MOST: usize = 512;
pub const UNMERGED: &str = "unmerged\n";

static KNOWN: Mutex<BTreeMap<String, Since>> = Mutex::new(BTreeMap::new());

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Since {
    pub at: String,
    pub merging: bool,
}

pub fn common(programs: &Programs, path: &Path, [a, b]: [&str; 2]) -> Option<String> {
    let ran = quiet(programs, path, &["merge-base", a, b]);
    let at = ran.out.trim().to_string();
    (ran.ok && !at.is_empty()).then_some(at)
}

fn found(programs: &Programs, path: &Path, revisions: [&str; 3]) -> Option<Since> {
    let [head, base, merging] = revisions;
    let common = |a: &str, b: &str| common(programs, path, [a, b]);
    if !merging.is_empty() && common(merging, base).as_deref() == Some(merging) {
        let at = merging.to_string();
        return Some(Since { at, merging: true });
    }
    common(head, base).map(|at| Since { at, merging: false })
}

pub fn since(programs: &Programs, path: &Path, base: &str) -> Since {
    let plain = || Since {
        at: base.to_string(),
        merging: false,
    };
    if base.is_empty() || base.starts_with('-') {
        return plain();
    }
    let asked = ["rev-parse", "--revs-only", "HEAD", base, "MERGE_HEAD"];
    let ran = quiet(programs, path, &asked);
    let mut each = lines(&ran.out);
    let (Some(head), Some(tip)) = (each.next(), each.next()) else {
        return plain();
    };
    let merging = each.next().unwrap_or("");
    let key = format!("{head} {tip} {merging}");
    let known = || KNOWN.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(since) = known().get(&key) {
        return since.clone();
    }
    let Some(since) = found(programs, path, [head, tip, merging]) else {
        return plain();
    };
    let mut known = known();
    if known.len() >= MOST {
        known.clear();
    }
    known.insert(key, since.clone());
    since
}

pub fn at(programs: &Programs, path: &Path, base: &str) -> String {
    let opened = Apart::open(programs, path);
    opened.map_or_else(
        |_| String::new(),
        |apart| since(&apart.programs, path, base).at,
    )
}

fn named(programs: &Programs, path: &Path, compared: &[&str]) -> HashSet<String> {
    let asked = [
        &["diff", "--name-only", "--no-renames", "-z"][..],
        &SHUT,
        compared,
    ]
    .concat();
    let ran = quiet(programs, path, &asked);
    let names = ran
        .out
        .split('\0')
        .filter(|name| ran.ok && !name.is_empty());
    names.map(str::to_string).collect()
}

pub fn marked(programs: &Programs, path: &Path, (diff, lead): (String, &str)) -> String {
    let left = named(programs, path, &["--diff-filter=U"]);
    let mut left: Vec<&String> = left.iter().collect();
    left.sort();
    let mark = |mut diff: String, name: &String| {
        let head = format!("{HEAD}a/{lead}{name} b/{lead}{name}\n");
        let starts = diff.match_indices(&head).map(|(at, _)| at);
        let mut starts = starts.filter(|at| *at == 0 || diff[..*at].ends_with('\n'));
        match starts.next() {
            Some(at) => diff.insert_str(at + head.len(), UNMERGED),
            None => diff.push_str(&format!("{head}{UNMERGED}")),
        }
        diff
    };
    left.into_iter().fold(diff, mark)
}

#[derive(Debug, Default)]
pub struct Theirs {
    pub moved: HashSet<String>,
    pub shared: HashSet<String>,
}

pub fn theirs(
    programs: &Programs,
    path: &Path,
    (tree, before, base): (&str, &str, &str),
) -> Theirs {
    let Ok(apart) = Apart::open(programs, path) else {
        return Theirs::default();
    };
    let programs = &apart.programs;
    let now = since(programs, path, base).at;
    if before.is_empty() || before == now {
        return Theirs::default();
    }
    let moved = named(programs, path, &[before, &now]);
    let ours = [
        named(programs, path, &[before, tree]),
        named(programs, path, &[&now]),
    ];
    let shared = ours.iter().flatten().filter(|name| moved.contains(*name));
    let shared = shared.cloned().collect();
    Theirs { moved, shared }
}

#[cfg(test)]
mod tests;
