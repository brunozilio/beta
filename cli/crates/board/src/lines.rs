use crate::apart::Apart;
use crate::basing::since;
use crate::card::Card;
use crate::git::quiet;
use crate::machine::Programs;
use crate::tasks::{path_of, prefix_of, trees_of};
use crate::value::{figure, object, string, text};
use crate::web::asked;
use json::Value;
use std::fs;
use std::path::{Component, Path};

pub const MOST: usize = 400;
const LARGEST: usize = 8 * 1024 * 1024;
const LONGEST_PATH: usize = 1024;
const KEPT_OUT: [&str; 2] = [".git", ".agents"];

#[derive(Debug, PartialEq)]
struct Wanted {
    path: String,
    old: bool,
    from: usize,
    count: usize,
}

fn number(query: &str, name: &str, otherwise: usize) -> Result<usize, String> {
    match asked(query, name) {
        None => Ok(otherwise),
        Some(given) => given
            .parse()
            .map_err(|_| format!("give {name} as a whole number")),
    }
}

fn wanted(query: &str) -> Result<Wanted, String> {
    let old = match asked(query, "side").as_deref() {
        None | Some("new") => false,
        Some("old") => true,
        Some(_) => return Err("give side as old or new".to_string()),
    };
    let from = number(query, "from", 1)?;
    let count = number(query, "count", 20)?;
    if from == 0 {
        return Err("lines are counted from 1; give from as 1 or more".to_string());
    }
    if count > MOST {
        return Err(format!("ask for {MOST} lines at most at a time"));
    }
    let path = asked(query, "path").unwrap_or_default();
    Ok(Wanted {
        path,
        old,
        from,
        count,
    })
}

fn plain(path: &str) -> Result<(), String> {
    let refused = || Err(format!("{path} is not a file of this task's changes"));
    if path.is_empty() || path.len() > LONGEST_PATH || path.contains(['\0', '\\']) {
        return refused();
    }
    let mut parts = Path::new(path).components();
    let fine = parts.all(|part| match part {
        Component::Normal(name) => !KEPT_OUT.iter().any(|kept| name == *kept),
        _ => false,
    });
    if !fine || path.ends_with('/') {
        return refused();
    }
    Ok(())
}

fn placed(card: &Card, path: &str) -> Option<(Value, String)> {
    let trees = trees_of(card).into_iter();
    let fitting = trees.filter_map(|tree| {
        let prefix = prefix_of(card, &tree);
        let rest = match prefix.as_str() {
            "" => Some(path.to_string()),
            prefix => path.strip_prefix(&format!("{prefix}/")).map(str::to_string),
        };
        rest.map(|rest| (prefix.len(), tree, rest))
    });
    let longest = fitting.max_by_key(|(length, _, _)| *length);
    longest.map(|(_, tree, rest)| (tree, rest))
}

fn listed(programs: &Programs, root: &Path, names: [&str; 2]) -> bool {
    let asked = [
        "--literal-pathspecs",
        "ls-files",
        "--cached",
        "--others",
        "--exclude-standard",
        "-z",
        "--",
        names[0],
        names[1],
    ];
    let ran = quiet(programs, root, &asked);
    let found: Vec<&str> = ran.out.split('\0').collect();
    ran.ok && names.iter().all(|name| found.contains(name))
}

fn current(programs: &Programs, root: &Path, path: &str) -> Result<String, String> {
    let away = || format!("{path} is not a file of this task's changes");
    let root = root.canonicalize().map_err(|_| away())?;
    let file = root.join(path).canonicalize().map_err(|_| away())?;
    let real = file.strip_prefix(&root).map_err(|_| away())?;
    let real = real.to_str().ok_or_else(away)?;
    plain(real).map_err(|_| away())?;
    if !file.is_file() || !listed(programs, &root, [path, real]) {
        return Err(away());
    }
    let size = fs::metadata(&file).map_or(0, |found| found.len());
    if size > LARGEST as u64 {
        return Err(format!("{path} is too large to show here"));
    }
    let bytes = fs::read(&file).map_err(|why| format!("could not read {path}: {why}"))?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

fn former(programs: &Programs, root: &Path, (base, path): (&str, &str)) -> Result<String, String> {
    if base.is_empty() || base.starts_with('-') {
        return Err("this task has no base to compare with yet".to_string());
    }
    let named = format!("{}:{path}", since(programs, root, base).at);
    let ran = quiet(programs, root, &["cat-file", "blob", &named]);
    if !ran.ok {
        return Err(format!("{path} is not in the code this task started from"));
    }
    if ran.out.len() > LARGEST {
        return Err(format!("{path} is too large to show here"));
    }
    Ok(ran.out)
}

fn cut(whole: &str, from: usize, count: usize) -> (Vec<Value>, usize) {
    let mut lines: Vec<&str> = whole.split('\n').collect();
    if whole.is_empty() || whole.ends_with('\n') {
        lines.pop();
    }
    let total = lines.len();
    let start = from.saturating_sub(1).min(total);
    let end = start.saturating_add(count).min(total);
    let taken = lines[start..end].iter().map(|line| string(*line));
    (taken.collect(), total)
}

pub fn range(programs: &Programs, card: &Card, query: &str) -> Result<Value, String> {
    let wanted = wanted(query)?;
    plain(&wanted.path)?;
    let (tree, path) = placed(card, &wanted.path)
        .ok_or_else(|| format!("{} is not a file of this task's changes", wanted.path))?;
    plain(&path)?;
    let root = path_of(&tree);
    let apart = Apart::open(programs, &root)?;
    let programs = &apart.programs;
    let whole = match wanted.old {
        true => former(programs, &root, (text(&tree, "base"), &path))?,
        false => current(programs, &root, &path)?,
    };
    let (lines, total) = cut(&whole, wanted.from, wanted.count);
    Ok(object(vec![
        ("path", string(wanted.path)),
        ("side", string(if wanted.old { "old" } else { "new" })),
        ("from", figure(wanted.from as u64)),
        ("lines", Value::Array(lines)),
        ("total", figure(total as u64)),
    ]))
}

#[cfg(test)]
mod tests;
