use crate::apart::Apart;
use crate::card::Card;
use crate::git::quiet;
use crate::machine::Programs;
use crate::store::private_folder;
use crate::tasks::{path_of, trees_of};
use std::fs;
use std::io::Read;
use std::path::{Component, Path, PathBuf};

const SPENT: &str = "spent";
const TAG: &str = "CACHEDIR.TAG";
const SIGN: &[u8] = b"Signature: 8a477f597d28d172789f06886806bc55";
const IGNORED: [&str; 6] = [
    "ls-files",
    "--others",
    "--ignored",
    "--exclude-standard",
    "--directory",
    "-z",
];
const KEPT: [&str; 6] = [
    "ls-files",
    "--cached",
    "--others",
    "--exclude-standard",
    "-z",
    "--",
];

fn folder(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|found| found.is_dir())
}

fn tagged(path: &Path) -> bool {
    let tag = path.join(TAG);
    let plain = fs::symlink_metadata(&tag).is_ok_and(|found| found.is_file());
    let signed = || {
        let mut read = Vec::new();
        let opened = fs::File::open(&tag);
        let taken = opened.map(|file| file.take(SIGN.len() as u64).read_to_end(&mut read));
        taken.is_ok_and(|taken| taken.is_ok()) && read == SIGN
    };
    folder(path) && !path.join(".git").exists() && plain && signed()
}

fn reached(from: &Path, inside: &Path) -> bool {
    let mut at = from.to_path_buf();
    folder(&at)
        && inside.components().all(|part| {
            at.push(part);
            matches!(part, Component::Normal(_)) && folder(&at)
        })
}

fn within(tasks: &Path, path: &Path) -> bool {
    let inside = path.strip_prefix(tasks);
    inside.is_ok_and(|inside| inside.components().count() > 0 && reached(tasks, inside))
}

fn generated(tasks: &Path, path: &Path) -> bool {
    within(tasks, path) && tagged(path)
}

pub fn found(programs: &Programs, card: &Card, tasks: &Path) -> Vec<PathBuf> {
    let mut all = Vec::new();
    for path in trees_of(card).iter().map(path_of) {
        if !within(tasks, &path) {
            continue;
        }
        let Ok(apart) = Apart::open(programs, &path) else {
            continue;
        };
        let listed = quiet(&apart.programs, &path, &IGNORED);
        let named = listed.out.split('\0').filter_map(|name| {
            let name = name.strip_suffix('/')?;
            (!name.is_empty()).then(|| (name, path.join(name)))
        });
        let named = named.filter(|(_, at)| listed.ok && generated(tasks, at));
        all.extend(named.filter_map(|(name, at)| {
            let name = format!(":(literal){name}");
            let kept = quiet(&apart.programs, &path, &[&KEPT[..], &[&name]].concat());
            (kept.ok && kept.out.is_empty()).then_some(at)
        }));
    }
    all
}

pub fn taken(data: &Path, tasks: &Path, (path, name): (&Path, &str)) -> Option<bool> {
    if !generated(tasks, path) {
        return Some(false);
    }
    let aside = data.join(SPENT);
    private_folder(&aside).ok()?;
    let moved = fs::rename(path, aside.join(name));
    moved.is_ok().then_some(true)
}

pub fn emptied(data: &Path) {
    let aside = data.join(SPENT);
    if !folder(&aside) {
        return;
    }
    for entry in fs::read_dir(aside).into_iter().flatten().flatten() {
        let _ = fs::remove_dir_all(entry.path());
    }
}

#[cfg(test)]
mod tests;
