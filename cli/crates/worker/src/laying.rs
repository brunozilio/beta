use std::collections::BTreeMap;
use std::fs;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use toolbox::worktree::{Linked, POINTER, linked, plain};

pub mod bringing;
pub mod kept;
mod settling;

const SHARED: [&str; 9] = [
    "HEAD",
    "config",
    "packed-refs",
    "shallow",
    "info",
    "objects",
    "refs",
    "reftable",
    "lfs",
];
const BROUGHT: [&str; 4] = ["objects", "refs", "reftable", "lfs"];
const QUIET: [&str; 4] = [
    "-c",
    "core.fsmonitor=false",
    "-c",
    "core.hooksPath=/dev/null",
];
const ELSEWHERE: [&str; 3] = ["GIT_DIR", "GIT_WORK_TREE", "GIT_INDEX_FILE"];
const LOCK: &str = ".lock";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Meta {
    pub mode: u32,
    pub size: u64,
    pub at: i128,
}

pub type Listed = BTreeMap<String, Meta>;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Place {
    pub root: PathBuf,
    pub trees: Vec<PathBuf>,
    pub commons: Vec<PathBuf>,
    pub admins: Vec<PathBuf>,
    pub brought: Vec<PathBuf>,
}

fn children(root: &Path) -> Vec<PathBuf> {
    let inside = fs::read_dir(root).into_iter().flatten().flatten();
    let folders = inside.filter(|each| each.file_type().is_ok_and(|kind| kind.is_dir()));
    let mut found: Vec<PathBuf> = folders.map(|each| each.path()).collect();
    found.sort();
    found
}

impl Place {
    pub fn of(root: &Path, brought: Vec<PathBuf>) -> Place {
        let mut place = Place {
            root: root.to_path_buf(),
            brought,
            ..Place::default()
        };
        for tree in [vec![root.to_path_buf()], children(root)].concat() {
            let Some(Linked { common, admin }) = linked(&tree) else {
                continue;
            };
            place.trees.push(tree);
            place.admins.push(admin);
            if !place.commons.contains(&common) {
                place.commons.push(common);
            }
        }
        place
    }

    pub fn loose(&self) -> Option<&Path> {
        let whole = self.trees.contains(&self.root);
        (!whole).then_some(self.root.as_path())
    }

    pub fn prototype(&self) -> Option<PathBuf> {
        let loose = self.loose().filter(|_| !self.trees.is_empty())?;
        Some(toolbox::tasks::prototype(loose))
    }

    fn drafted(&self) -> Result<Vec<PathBuf>, String> {
        let written = self.prototype().filter(|folder| plain(folder));
        let Some((folder, admin)) = written.zip(self.admins.first()) else {
            return Ok(Vec::new());
        };
        let mut git = quiet(&folder);
        git.arg("--git-dir").arg(admin).args(["--work-tree", "."]);
        let fresh = names(git, &folder, "-co")?;
        let mut found: Vec<PathBuf> = fresh.iter().map(|name| folder.join(name)).collect();
        for tree in &self.trees {
            let copy = folder.join(tree.file_name().unwrap_or_default());
            let known = names(quiet(tree), tree, "-c")?;
            found.extend(known.iter().map(|name| copy.join(name)));
        }
        found.retain(|path| path.parent().is_some_and(plain));
        Ok(found)
    }

    pub fn folders(&self) -> Vec<String> {
        let all = std::iter::once(&self.root).chain(&self.commons);
        all.chain(&self.brought).map(|each| shown(each)).collect()
    }

    pub fn gits(&self) -> Vec<String> {
        let shared = self.commons.iter();
        let shared = shared.flat_map(|common| BROUGHT.map(|name| common.join(name)));
        let all = shared.chain(self.admins.iter().cloned());
        all.map(|each| shown(&each)).collect()
    }

    pub fn listed(&self) -> Result<Listed, String> {
        let mut found = Listed::new();
        for tree in &self.trees {
            added(&mut found, &tree.join(POINTER));
            for name in tracked(tree)? {
                added(&mut found, &tree.join(name));
            }
        }
        if let Some(loose) = self.loose() {
            let apart = self.prototype();
            walked(&mut found, loose, &|path| {
                self.trees.iter().any(|each| each == path) || apart.as_deref() == Some(path)
            });
            for path in self.drafted()? {
                added(&mut found, &path);
            }
        }
        let shared = self.commons.iter();
        let shared = shared.flat_map(|common| SHARED.map(|name| common.join(name)));
        let whole = shared.chain(self.admins.iter().cloned());
        for path in whole.chain(self.brought.iter().cloned()) {
            walked(&mut found, &path, &|_| false);
        }
        Ok(found)
    }
}

pub(crate) fn shown(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

pub(crate) fn meta(path: &Path) -> Option<Meta> {
    let found = fs::symlink_metadata(path).ok()?;
    let kind = found.file_type();
    (kind.is_file() || kind.is_symlink()).then(|| Meta {
        mode: found.mode(),
        size: found.size(),
        at: i128::from(found.mtime()) * 1_000_000_000 + i128::from(found.mtime_nsec()),
    })
}

fn added(found: &mut Listed, path: &Path) {
    let name = path.to_str().filter(|name| !name.contains('\n'));
    if let Some((name, meta)) = name.zip(meta(path)) {
        found.insert(name.to_string(), meta);
    }
}

fn walked(found: &mut Listed, path: &Path, skips: &dyn Fn(&Path) -> bool) {
    let Ok(kind) = fs::symlink_metadata(path).map(|found| found.file_type()) else {
        return;
    };
    if !kind.is_dir() {
        if !path.as_os_str().as_bytes().ends_with(LOCK.as_bytes()) {
            added(found, path);
        }
        return;
    }
    for each in fs::read_dir(path).into_iter().flatten().flatten() {
        if !skips(&each.path()) {
            walked(found, &each.path(), skips);
        }
    }
}

fn quiet(tree: &Path) -> Command {
    let mut git = Command::new("git");
    for name in ELSEWHERE {
        git.env_remove(name);
    }
    git.args(QUIET)
        .current_dir(tree)
        .env("GIT_OPTIONAL_LOCKS", "0")
        .stdin(Stdio::null());
    git
}

pub fn tracked(tree: &Path) -> Result<Vec<String>, String> {
    names(quiet(tree), tree, "-co")
}

fn names(mut git: Command, tree: &Path, which: &str) -> Result<Vec<String>, String> {
    let ran = git
        .args(["ls-files", "-z", which, "--exclude-standard"])
        .output()
        .map_err(|error| format!("cannot run git: {error}"))?;
    if !ran.status.success() {
        let why = String::from_utf8_lossy(&ran.stderr).trim().to_string();
        return Err(format!(
            "cannot list the files of {}: {why}",
            tree.display()
        ));
    }
    let names = ran.stdout.split(|byte| *byte == 0);
    let names = names.filter(|name| !name.is_empty());
    Ok(names
        .filter_map(|name| std::str::from_utf8(name).ok().map(str::to_string))
        .collect())
}

#[cfg(test)]
mod tests;
