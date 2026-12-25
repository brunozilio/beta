use crate::apart::Apart;
use crate::basing;
use crate::git::{DIFF, OURS, SHUT, git, led, quiet};
use crate::machine::Programs;
use std::path::Path;

const COMMITS: &str = "50";
const THEIRS: &str = "FETCH_HEAD";
const LEFT_OUT: &str = ".agents";

pub fn fetch(programs: &Programs, path: &Path, base: &str) -> Result<(), String> {
    let apart = Apart::open(programs, path)?;
    let asked = ["fetch", "--quiet", "origin", base];
    git(&apart.programs, path, &asked).map(|_| ())
}

pub fn joined(programs: &Programs, path: &Path, branch: &str) -> Result<(), String> {
    let apart = Apart::open(programs, path)?;
    let run = |line: &[&str]| quiet(&apart.programs, path, line);
    let from = format!("refs/heads/{branch}");
    let sent = run(&["fetch", "--quiet", "origin", &from]);
    if !sent.ok || run(&["merge-base", "--is-ancestor", THEIRS, "HEAD"]).ok {
        return Ok(());
    }
    let subject = format!("chore: take in what was sent to {branch}");
    if !run(&["merge", "--quiet", "--no-verify", "-m", &subject, THEIRS]).ok {
        run(&["merge", "--abort"]);
        return Err(format!(
            "the branch {branch} has changes on GitHub that conflict with this task's; ask the agent to merge them"
        ));
    }
    apart.committed()
}

pub fn head(programs: &Programs, path: &Path) -> String {
    let read = |apart: Apart| git(&apart.programs, path, &["rev-parse", "HEAD"]);
    Apart::open(programs, path)
        .and_then(read)
        .unwrap_or_default()
}

pub fn untouched(programs: &Programs, path: &Path, base: &str) -> bool {
    let asked = ["merge-base", "--is-ancestor", "HEAD", base];
    Apart::open(programs, path).is_ok_and(|apart| quiet(&apart.programs, path, &asked).ok)
}

pub fn changes(
    programs: &Programs,
    path: &Path,
    (base, prefix): (&str, &str),
    head: &str,
) -> Option<String> {
    let apart = Apart::open(programs, path).ok()?;
    let since = basing::common(&apart.programs, path, [head, base]);
    let since = since.unwrap_or_else(|| base.to_string());
    let (_, sides) = led(prefix);
    let sides = sides.each_ref().map(String::as_str);
    let asked = [&DIFF[..], &sides, &SHUT, &["-U3", &since, head], &OURS].concat();
    let ran = quiet(&apart.programs, path, &asked);
    ran.ok.then_some(ran.out)
}

pub fn all_shown(programs: &Programs, path: &Path, (base, head): (&str, &str)) -> bool {
    let range = format!("{base}...{head}");
    let how = ["diff", "--quiet", "--no-ext-diff", "--no-textconv"];
    let what = ["--ignore-submodules=none", &range, "--", LEFT_OUT];
    let asked = [&how[..], &what].concat();
    Apart::open(programs, path).is_ok_and(|apart| quiet(&apart.programs, path, &asked).ok)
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
