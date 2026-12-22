use crate::apart::Apart;
use crate::git::{STAGED, git, lines, nested};
use crate::machine::Programs;
use crate::value::{figure, object, string};
use json::Value;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::Path;

const OURS: [&str; 5] = ["add", "--all", "--", ".", ":(exclude).agents"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rewound {
    pub path: String,
    pub status: String,
    pub added: u64,
    pub removed: u64,
}

impl Rewound {
    pub fn value(&self) -> Value {
        object(vec![
            ("path", string(&self.path)),
            ("status", string(&self.status)),
            ("added", figure(self.added)),
            ("removed", figure(self.removed)),
        ])
    }
}

pub fn snapshot(programs: &Programs, path: &Path, name: &str) -> Result<String, String> {
    let apart = Apart::open(programs, path)?;
    let index = std::env::temp_dir().join(format!("board-snapshot-{name}"));
    let held = index.to_string_lossy().into_owned();
    let taken = taken(&apart.programs, path, &held);
    let _ = fs::remove_file(&index);
    taken
}

fn taken(programs: &Programs, path: &Path, index: &str) -> Result<String, String> {
    let run = |arguments: &[&str]| {
        let line = [&["git", "--no-optional-locks"], arguments].concat();
        programs.run_with(&line, path, (None, &[("GIT_INDEX_FILE", index)]))
    };
    if !run(&["read-tree", "HEAD"]).ok {
        run(&["read-tree", "--empty"]);
    }
    let failed = |what: &str, err: &str| {
        let err = err.trim();
        format!("git {what} failed in {}: {err}", path.display())
    };
    let kept = nested(&run(&STAGED).out);
    let kept: Vec<&str> = kept.iter().map(String::as_str).collect();
    let added = run(&[&OURS[..], &kept].concat());
    if !added.ok {
        return Err(failed("add", &added.err));
    }
    let tree = run(&["write-tree"]);
    match tree.ok {
        true => Ok(tree.out.trim().to_string()),
        false => Err(failed("write-tree", &tree.err)),
    }
}

pub fn since(
    programs: &Programs,
    path: &Path,
    (tree, name): (&str, &str),
) -> Result<Vec<Rewound>, String> {
    let now = snapshot(programs, path, name)?;
    let apart = Apart::open(programs, path)?;
    let programs = &apart.programs;
    let compared = |what: &str| {
        let asked = ["diff-tree", "-r", "--no-renames", what, tree, &now];
        git(programs, path, &asked)
    };
    let (statuses, counts) = (compared("--name-status")?, compared("--numstat")?);
    let mut counted = HashMap::new();
    for line in lines(&counts) {
        let mut parts = line.splitn(3, '\t');
        let mut number = || parts.next().and_then(|part| part.parse().ok()).unwrap_or(0);
        let (added, removed): (u64, u64) = (number(), number());
        counted.insert(parts.next().unwrap_or(""), (added, removed));
    }
    let each = |line: &str| {
        let (status, file) = line.split_once('\t').unwrap_or((line, ""));
        let (added, removed) = counted.get(file).copied().unwrap_or((0, 0));
        Rewound {
            path: file.to_string(),
            status: status.to_string(),
            added,
            removed,
        }
    };
    Ok(lines(&statuses).map(each).collect())
}

pub fn rewind(
    programs: &Programs,
    path: &Path,
    (at, spared): ((&str, &str), &HashSet<String>),
) -> Result<(), String> {
    let mut changed = since(programs, path, at)?;
    changed.retain(|file| !spared.contains(&file.path));
    let (fresh, restored): (Vec<_>, Vec<_>) = changed.iter().partition(|file| file.status == "A");
    for file in fresh {
        let _ = fs::remove_file(path.join(&file.path));
    }
    if restored.is_empty() {
        return Ok(());
    }
    let source = format!("--source={}", at.0);
    let named: Vec<String> = restored
        .iter()
        .map(|file| format!(":(literal){}", file.path))
        .collect();
    let mut asked = vec!["restore", source.as_str(), "--worktree", "--"];
    asked.extend(named.iter().map(String::as_str));
    let apart = Apart::open(programs, path)?;
    git(&apart.programs, path, &asked).map(|_| ())
}

#[cfg(test)]
mod tests;
