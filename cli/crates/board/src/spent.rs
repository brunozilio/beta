use crate::apart::Apart;
use crate::git::{LINKED, OURS, STAGED, quiet};
use crate::machine::Programs;
use std::path::Path;

fn nesting(programs: &Programs, path: &Path) -> bool {
    let staged = quiet(programs, path, &STAGED);
    let linked = staged
        .out
        .split('\0')
        .filter(|each| each.starts_with(LINKED));
    let mut paths = linked.filter_map(|each| each.split_once('\t'));
    !staged.ok || paths.any(|(_, inside)| path.join(inside).join(".git").exists())
}

pub fn unsent(programs: &Programs, path: &Path, head: &str) -> bool {
    let none = |asked: &[&str]| {
        let ran = quiet(
            programs,
            path,
            &[&["rev-list", "--count", "HEAD"], asked].concat(),
        );
        ran.ok && ran.out.trim() == "0"
    };
    let merged = format!("^{head}");
    (head.is_empty() || !none(&[&merged])) && !none(&["--not", "--remotes"])
}

pub fn spent(programs: &Programs, path: &Path, head: &str) -> bool {
    let Ok(apart) = Apart::open(programs, path) else {
        return false;
    };
    let programs = &apart.programs;
    let asked = ["status", "--porcelain", "--ignore-submodules=all"];
    let status = quiet(programs, path, &[&asked[..], &OURS].concat());
    if !status.ok || !status.out.trim().is_empty() || nesting(programs, path) {
        return false;
    }
    !unsent(programs, path, head)
}
