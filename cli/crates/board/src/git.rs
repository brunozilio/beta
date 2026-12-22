use crate::machine::{Programs, Ran};
use std::fs;
use std::path::{Path, PathBuf};
use std::thread;

const QUIET: [&str; 2] = ["git", "--no-optional-locks"];
const OURS: [&str; 3] = ["--", ".", ":(exclude).agents"];
const SLUG: usize = 40;
const BRANCH: usize = 80;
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

fn integration(programs: &Programs, repo: &Path) -> String {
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

pub fn unaccented(letter: char) -> char {
    match letter {
        'À'..='Å' | 'Ā' | 'Ă' | 'Ą' => 'A',
        'à'..='å' | 'ā' | 'ă' | 'ą' => 'a',
        'Ç' | 'Ć' | 'Ĉ' | 'Ċ' | 'Č' => 'C',
        'ç' | 'ć' | 'ĉ' | 'ċ' | 'č' => 'c',
        'Ď' => 'D',
        'ď' => 'd',
        'È'..='Ë' | 'Ē' | 'Ĕ' | 'Ė' | 'Ę' | 'Ě' => 'E',
        'è'..='ë' | 'ē' | 'ĕ' | 'ė' | 'ę' | 'ě' => 'e',
        'Ĝ' | 'Ğ' | 'Ġ' | 'Ģ' => 'G',
        'ĝ' | 'ğ' | 'ġ' | 'ģ' => 'g',
        'Ì'..='Ï' | 'Ĩ' | 'Ī' | 'Ĭ' | 'Į' | 'İ' => 'I',
        'ì'..='ï' | 'ĩ' | 'ī' | 'ĭ' | 'į' => 'i',
        'Ñ' | 'Ń' | 'Ņ' | 'Ň' => 'N',
        'ñ' | 'ń' | 'ņ' | 'ň' => 'n',
        'Ò'..='Ö' | 'Ō' | 'Ŏ' | 'Ő' => 'O',
        'ò'..='ö' | 'ō' | 'ŏ' | 'ő' => 'o',
        'Ŕ' | 'Ŗ' | 'Ř' => 'R',
        'ŕ' | 'ŗ' | 'ř' => 'r',
        'Ś' | 'Ŝ' | 'Ş' | 'Š' | 'Ș' => 'S',
        'ś' | 'ŝ' | 'ş' | 'š' | 'ș' => 's',
        'Ţ' | 'Ť' | 'Ț' => 'T',
        'ţ' | 'ť' | 'ț' => 't',
        'Ù'..='Ü' | 'Ũ' | 'Ū' | 'Ŭ' | 'Ů' | 'Ű' | 'Ų' => 'U',
        'ù'..='ü' | 'ũ' | 'ū' | 'ŭ' | 'ů' | 'ű' | 'ų' => 'u',
        'Ý' | 'Ŷ' | 'Ÿ' => 'Y',
        'ý' | 'ŷ' | 'ÿ' => 'y',
        'Ź' | 'Ż' | 'Ž' => 'Z',
        'ź' | 'ż' | 'ž' => 'z',
        other => other,
    }
}

fn shortened(name: &str, longest: usize) -> &str {
    let Some((at, next)) = name.char_indices().nth(longest) else {
        return name.trim_end_matches('-');
    };
    let kept = &name[..at];
    let whole = next == '-';
    let last = kept.rfind('-').filter(|_| !whole);
    kept[..last.unwrap_or(at)].trim_end_matches('-')
}

pub fn slug(text: &str) -> String {
    let marks = |letter: &char| !('\u{300}'..='\u{36f}').contains(letter);
    let plain = text.chars().filter(marks).map(unaccented);
    let plain: String = plain.collect::<String>().to_lowercase();
    let words = plain.split(|letter: char| !letter.is_ascii_alphanumeric());
    let words: Vec<&str> = words.filter(|word| !word.is_empty()).collect();
    shortened(&words.join("-"), SLUG).to_string()
}

pub fn branch_for(key: &str, title: &str) -> (String, String) {
    let safe = |letter: char| letter.is_ascii_alphanumeric() || "._-".contains(letter);
    let folder: String = key
        .chars()
        .map(|letter| if safe(letter) { letter } else { '-' })
        .collect();
    let mut branch = format!("task/{}", folder.to_lowercase());
    if !title.is_empty() {
        branch = format!("{branch}-{}", slug(title));
    }
    (folder, shortened(&branch, BRANCH).to_string())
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
    if at.exists() {
        let branch = git(programs, at, &["rev-parse", "--abbrev-ref", "HEAD"])?;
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

pub fn changes(programs: &Programs, path: &Path, (base, prefix): (&str, &str)) -> String {
    if !path.exists() {
        return String::new();
    }
    let lead = match prefix {
        "" => String::new(),
        prefix => format!("{prefix}/"),
    };
    let (from, to) = (
        format!("--src-prefix=a/{lead}"),
        format!("--dst-prefix=b/{lead}"),
    );
    let diff = ["diff", "--no-color", "--no-ext-diff", &from, &to];
    let tracked = [&diff[..], &["-U3", base], &OURS].concat();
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
    let mut whole = if tracked.ok {
        tracked.out
    } else {
        String::new()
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
    whole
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
    let asked = [
        "git",
        "ls-files",
        "--cached",
        "--others",
        "--exclude-standard",
    ];
    let ran = programs.run(&asked, path);
    match ran.ok {
        true => lines(&ran.out).map(str::to_string).collect(),
        false => Vec::new(),
    }
}

pub fn dirty(programs: &Programs, path: &Path) -> bool {
    let asked = [&["status", "--porcelain"][..], &OURS].concat();
    let ran = quiet(programs, path, &asked);
    ran.ok && !ran.out.trim().is_empty()
}

pub fn ahead(programs: &Programs, path: &Path, base: &str) -> u64 {
    let range = format!("{base}..HEAD");
    let ran = programs.run(&["git", "rev-list", "--count", &range], path);
    ran.out.trim().parse().unwrap_or(0)
}

pub fn commit_all(programs: &Programs, path: &Path, message: &str) -> Result<(), String> {
    git(programs, path, &[&["add", "--all"][..], &OURS].concat())?;
    git(programs, path, &["commit", "--quiet", "-m", message]).map(|_| ())
}

pub fn push(programs: &Programs, path: &Path, branch: &str) -> Result<(), String> {
    let asked = ["push", "--quiet", "--set-upstream", "origin", branch];
    git(programs, path, &asked).map(|_| ())
}

pub fn drop_worktree(programs: &Programs, repo: &Path, path: &str) {
    if PathBuf::from(path).exists() {
        programs.run(&["git", "worktree", "remove", "--force", path], repo);
    }
}

#[cfg(test)]
mod tests;
