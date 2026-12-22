use crate::git::{git, quiet};
use crate::machine::Programs;
use std::path::Path;

pub fn fetch(programs: &Programs, path: &Path, base: &str) -> Result<(), String> {
    git(programs, path, &["fetch", "--quiet", "origin", base]).map(|_| ())
}

pub fn head(programs: &Programs, path: &Path) -> String {
    git(programs, path, &["rev-parse", "HEAD"]).unwrap_or_default()
}

pub fn unresolved(programs: &Programs, path: &Path) -> bool {
    let left = quiet(programs, path, &["ls-files", "--unmerged"]);
    if !left.out.trim().is_empty() {
        return true;
    }
    let marks = quiet(programs, path, &["diff", "--check", "HEAD"]);
    marks.out.contains("leftover conflict marker")
}

#[cfg(test)]
mod tests;
