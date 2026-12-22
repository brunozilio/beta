use crate::apart::Apart;
use crate::git::{SHUT, git, quiet};
use crate::machine::Programs;
use std::path::Path;

const COMMITS: &str = "50";

pub fn fetch(programs: &Programs, path: &Path, base: &str) -> Result<(), String> {
    let apart = Apart::open(programs, path)?;
    let asked = ["fetch", "--quiet", "origin", base];
    git(&apart.programs, path, &asked).map(|_| ())
}

pub fn head(programs: &Programs, path: &Path) -> String {
    let read = |apart: Apart| git(&apart.programs, path, &["rev-parse", "HEAD"]);
    Apart::open(programs, path)
        .and_then(read)
        .unwrap_or_default()
}

pub fn commits(programs: &Programs, path: &Path, base: &str) -> Vec<String> {
    let Ok(apart) = Apart::open(programs, path) else {
        return Vec::new();
    };
    let range = format!("{base}..HEAD");
    let asked = [
        "log",
        "--no-show-signature",
        "--no-decorate",
        "--oneline",
        "-n",
        COMMITS,
        &range,
    ];
    let ran = quiet(&apart.programs, path, &asked);
    let lines = ran.out.lines().filter(|_| ran.ok);
    lines.map(str::to_string).collect()
}

pub fn unresolved(programs: &Programs, path: &Path) -> bool {
    let Ok(apart) = Apart::open(programs, path) else {
        return true;
    };
    let programs = &apart.programs;
    let left = quiet(programs, path, &["ls-files", "--unmerged"]);
    if !left.out.trim().is_empty() {
        return true;
    }
    let marks = quiet(
        programs,
        path,
        &[&["diff", "--check"][..], &SHUT, &["HEAD"]].concat(),
    );
    marks.out.contains("leftover conflict marker")
}

#[cfg(test)]
mod tests;
