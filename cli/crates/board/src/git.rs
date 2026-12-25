use crate::apart::{Apart, unfiltered};
use crate::basing;
use crate::branches::{branch_for, unaccented};
use crate::machine::{Programs, Ran};
use std::fs;
use std::path::{Path, PathBuf};
use std::thread;

const UNSIGNED: &str = "could not read Username";
const CONNECT: &str = "GitHub is not connected for the owner of this task; they connect it in Settings, Accounts, and then try again";
const QUIET: [&str; 2] = ["git", "--no-optional-locks"];
pub const DIFF: [&str; 4] = ["diff", "--no-color", "--no-ext-diff", "--no-textconv"];
pub const OURS: [&str; 3] = ["--", ".", ":(exclude).agents"];
pub const SHUT: [&str; 3] = [
    "--ignore-submodules=dirty",
    "--submodule=short",
    "--no-textconv",
];
pub const LINKED: &str = "160000 ";
const FRESH: usize = 200;
const AT_ONCE: usize = 8;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Repository {
    pub name: String,
    pub path: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Worktree {
    pub path: String,
    pub branch: String,
    pub base: String,
}

pub fn git(programs: &Programs, folder: &Path, arguments: &[&str]) -> Result<String, String> {
    let ran = programs.run(&[&["git"], arguments].concat(), folder);
    if ran.ok {
        return Ok(ran.out.trim().to_string());
    }
    let said = match ran.err.trim() {
        "" => ran.out.trim(),
        err => err,
    };
    let named = arguments.first().unwrap_or(&"");
    Err(format!(
        "git {named} failed in {}: {said}",
        folder.display()
    ))
}

pub fn quiet(programs: &Programs, folder: &Path, arguments: &[&str]) -> Ran {
    programs.run(&[&QUIET, arguments].concat(), folder)
}

pub fn by_name(a: &str, b: &str) -> std::cmp::Ordering {
    let plain = |text: &str| {
        text.chars()
            .map(unaccented)
            .collect::<String>()
            .to_lowercase()
    };
    plain(a).cmp(&plain(b)).then_with(|| a.cmp(b))
}

pub fn repositories(workspace: &Path) -> Vec<Repository> {
    let holds = |path: &Path| path.join(".git").exists();
    let named = |path: &Path| Repository {
        name: path
            .file_name()
            .map_or_else(String::new, |name| name.to_string_lossy().into_owned()),
        path: path.to_string_lossy().into_owned(),
    };
    let mut found = Vec::new();
    if holds(workspace) {
        found.push(named(workspace));
    }
    let entries = fs::read_dir(workspace).into_iter().flatten().flatten();
    let folders = entries.map(|entry| entry.path());
    let shown = folders.filter(|path| {
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        !name.starts_with('.') && path.is_dir() && holds(path)
    });
    found.extend(shown.map(|path| named(&path)));
    found.sort_by(|a, b| by_name(&a.name, &b.name));
    found
}

pub(crate) fn integration(programs: &Programs, repo: &Path) -> String {
    let asked = ["git", "symbolic-ref", "--short", "refs/remotes/origin/HEAD"];
    let head = programs.run(&asked, repo);
    let named = head.out.trim();
    if head.ok && !named.is_empty() {
        return named.to_string();
    }
    let candidates = ["main", "master", "develop"].map(|name| format!("origin/{name}"));
    let exists = |name: &String| {
        let asked = ["git", "rev-parse", "--verify", "--quiet", name];
        programs.run(&asked, repo).ok
    };
    let found = candidates.into_iter().find(exists);
    found.unwrap_or_else(|| "HEAD".to_string())
}

pub fn worktree(
    programs: &Programs,
    repo: &Path,
    (key, title): (&str, &str),
    at: &Path,
) -> Result<Worktree, String> {
    let (_, branch) = branch_for(key, title);
    let path = at.to_string_lossy().into_owned();
    programs.run(&["git", "fetch", "--quiet", "origin"], repo);
    let base = integration(programs, repo);
    let programs = &unfiltered(programs, repo);
    if at.exists() {
        let apart = Apart::open(programs, at)?;
        let branch = git(&apart.programs, at, &["rev-parse", "--abbrev-ref", "HEAD"])?;
        return Ok(Worktree { path, branch, base });
    }
    let named = format!("refs/heads/{branch}");
    let asked = ["git", "rev-parse", "--verify", "--quiet", &named];
    if programs.run(&asked, repo).ok {
        git(programs, repo, &["worktree", "add", &path, &branch])?;
    } else {
        let fresh = ["worktree", "add", "-b", &branch, &path, &base];
        git(programs, repo, &fresh)?;
    }
    Ok(Worktree { path, branch, base })
}

pub fn changes(programs: &Programs, path: &Path, shown: (&str, &str)) -> String {
    read(programs, path, shown).0
}

pub fn led(prefix: &str) -> (String, [String; 2]) {
    let lead = match prefix {
        "" => String::new(),
        prefix => format!("{prefix}/"),
    };
    let sides = ["--src-prefix=a/", "--dst-prefix=b/"].map(|side| format!("{side}{lead}"));
    (lead, sides)
}

pub fn read(programs: &Programs, path: &Path, (base, prefix): (&str, &str)) -> (String, bool) {
    if !path.exists() {
        return (String::new(), false);
    }
    let Ok(apart) = Apart::open(programs, path) else {
        return (String::new(), false);
    };
    let programs = &apart.programs;
    let since = basing::since(programs, path, base);
    let (lead, sides) = led(prefix);
    let diff = [&DIFF[..], &sides.each_ref().map(String::as_str)].concat();
    let tracked = [&diff[..], &SHUT, &["-U3", &since.at], &OURS].concat();
    let tracked = quiet(programs, path, &tracked);
    let listed = [&["ls-files", "--others", "--exclude-standard"][..], &OURS].concat();
    let listed = quiet(programs, path, &listed);
    let files: Vec<&str> = match listed.ok {
        true => lines(&listed.out).take(FRESH).collect(),
        false => Vec::new(),
    };
    let added = |file: &&str| {
        let one = [&diff[..], &["--no-index", "--", "/dev/null", file]].concat();
        quiet(programs, path, &one).out
    };
    let mut whole = match (tracked.ok, since.merging) {
        (true, true) => basing::marked(programs, path, (tracked.out, &lead)),
        (true, false) => tracked.out,
        (false, _) => String::new(),
    };
    for some in files.chunks(AT_ONCE) {
        thread::scope(|scope| {
            let each = some.iter().map(|file| scope.spawn(move || added(file)));
            let each: Vec<_> = each.collect();
            for one in each {
                whole.push_str(&one.join().unwrap_or_default());
            }
        });
    }
    (whole, tracked.ok && listed.ok)
}

pub fn lines(text: &str) -> impl Iterator<Item = &str> {
    text.split('\n').filter(|line| !line.is_empty())
}

pub fn counted(diff: &str) -> (u64, u64) {
    let starts = |sign: &str, head: &str| {
        let each = diff.split('\n');
        each.filter(|line| line.starts_with(sign) && !line.starts_with(head))
            .count() as u64
    };
    (starts("+", "+++"), starts("-", "---"))
}

pub fn files(programs: &Programs, path: &Path) -> Vec<String> {
    if !path.exists() {
        return Vec::new();
    }
    let asked = ["ls-files", "--cached", "--others", "--exclude-standard"];
    let Ok(apart) = Apart::open(programs, path) else {
        return Vec::new();
    };
    let ran = quiet(&apart.programs, path, &asked);
    match ran.ok {
        true => lines(&ran.out).map(str::to_string).collect(),
        false => Vec::new(),
    }
}

fn status(programs: &Programs, path: &Path, shut: &str) -> Option<String> {
    let asked = [&["status", "--porcelain", shut][..], &OURS].concat();
    let apart = Apart::open(programs, path).ok()?;
    let ran = quiet(&apart.programs, path, &asked);
    ran.ok.then(|| ran.out.trim().to_string())
}

pub fn dirty(programs: &Programs, path: &Path) -> bool {
    let left = status(programs, path, "--ignore-submodules=all");
    left.is_some_and(|left| !left.is_empty())
}

pub fn committed(programs: &Programs, path: &Path) -> bool {
    let left = status(programs, path, SHUT[0]);
    left.is_some_and(|left| left.is_empty())
}

pub fn ahead(programs: &Programs, path: &Path, base: &str) -> u64 {
    let range = format!("{base}..HEAD");
    let Ok(apart) = Apart::open(programs, path) else {
        return 0;
    };
    let ran = quiet(&apart.programs, path, &["rev-list", "--count", &range]);
    ran.out.trim().parse().unwrap_or(0)
}

pub fn commit_all(programs: &Programs, path: &Path, message: &str) -> Result<(), String> {
    let apart = Apart::open(programs, path)?;
    let programs = &apart.programs;
    let kept = nested(&quiet(programs, path, &STAGED).out);
    let kept: Vec<&str> = kept.iter().map(String::as_str).collect();
    git(
        programs,
        path,
        &[&["add", "--all"][..], &OURS, &kept].concat(),
    )?;
    let asked = ["commit", "--quiet", "--no-verify", "-m", message];
    git(programs, path, &asked)?;
    apart.committed()
}

pub const STAGED: [&str; 3] = ["ls-files", "--stage", "-z"];

pub fn nested(staged: &str) -> Vec<String> {
    let linked = staged.split('\0').filter(|each| each.starts_with(LINKED));
    let paths = linked.filter_map(|each| each.split_once('\t'));
    paths
        .map(|(_, path)| format!(":(exclude,literal){path}"))
        .collect()
}

pub fn push(programs: &Programs, path: &Path, branch: &str) -> Result<(), String> {
    let apart = Apart::open(programs, path)?;
    let programs = &apart.programs;
    if apart.large(path) {
        git(programs, path, &["lfs", "push", "origin", branch])?;
    }
    let asked = ["push", "--quiet", "--set-upstream", "origin", branch];
    git(programs, path, &asked)
        .map(|_| ())
        .map_err(|why| match why.contains(UNSIGNED) {
            true => CONNECT.to_string(),
            false => why,
        })
}

pub fn drop_worktree(programs: &Programs, repo: &Path, path: &str) {
    if PathBuf::from(path).exists() {
        programs.run(&["git", "worktree", "remove", "--force", path], repo);
    }
}

#[cfg(test)]
mod tests;
