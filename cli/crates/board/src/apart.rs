use crate::git::git;
use crate::machine::Programs;
use std::fs::{self, DirBuilder, OpenOptions};
use std::io::Write;
use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::SystemTime;
use toolbox::worktree::{Linked, POINTER, linked};

static COUNT: AtomicU64 = AtomicU64::new(0);
const HEAD: &str = "HEAD";
const INDEX: &str = "index";
const MERGING: &str = "MERGE_HEAD";
const OWN: &str = "config.worktree";
const DONE: [&str; 6] = [
    MERGING,
    "MERGE_MSG",
    "MERGE_MODE",
    "AUTO_MERGE",
    "CHERRY_PICK_HEAD",
    "REVERT_HEAD",
];
const LONGEST: u64 = 64 * 1024 * 1024;
const FILTERS: &str = r"^filter\..*\.(clean|smudge|process)$";
const LARGE: [&str; 2] = ["git-lfs ", "git lfs "];

pub struct Private(pub PathBuf);

impl Drop for Private {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

pub struct Apart {
    pub programs: Programs,
    held: Option<(Private, Linked)>,
}

fn unique(lead: &str) -> String {
    let count = COUNT.fetch_add(1, Ordering::SeqCst);
    format!("{lead}-{}-{count}", std::process::id())
}

pub fn private() -> Result<Private, String> {
    let at = std::env::temp_dir().join(unique("board-git"));
    let made = DirBuilder::new().mode(0o700).create(&at);
    made.map_err(|error| format!("cannot make {}: {error}", at.display()))?;
    Ok(Private(at))
}

fn moved((from, to): (&Path, &Path), name: &str) -> Result<(), String> {
    let Some(bytes) = read(&from.join(name)) else {
        return Ok(());
    };
    let at = fs::symlink_metadata(from.join(name)).and_then(|found| found.modified());
    replaced(to, name, (&bytes, at.ok()))
}

fn read(path: &Path) -> Option<Vec<u8>> {
    let found = fs::symlink_metadata(path).ok()?;
    let plain = found.is_file() && found.len() <= LONGEST;
    plain.then(|| fs::read(path).ok()).flatten()
}

fn hash(text: &str) -> bool {
    matches!(text.len(), 40 | 64) && text.bytes().all(|each| each.is_ascii_hexdigit())
}

fn pointing(head: &str) -> bool {
    let branch = head.strip_prefix("ref: refs/heads/");
    hash(head) || branch.is_some_and(|name| !name.is_empty() && !name.contains(['\n', '\0']))
}

fn swept(folder: &Path) {
    for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
        match entry.file_type() {
            Ok(kind) if kind.is_symlink() => {
                let _ = fs::remove_file(entry.path());
            }
            Ok(kind) if kind.is_dir() => swept(&entry.path()),
            _ => {}
        }
    }
}

fn replaced(
    folder: &Path,
    name: &str,
    (bytes, at): (&[u8], Option<SystemTime>),
) -> Result<(), String> {
    let draft = folder.join(unique(".board"));
    let written = || {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&draft)?;
        file.write_all(bytes)?;
        if let Some(at) = at {
            file.set_modified(at)?;
        }
        fs::rename(&draft, folder.join(name))
    };
    written().map_err(|error| {
        let _ = fs::remove_file(&draft);
        format!("cannot write {name} in {}: {error}", folder.display())
    })
}

fn laid(at: &Path, found: &Linked, tree: &Path) -> Result<(), String> {
    let broken = || format!("{} has no branch git can read", tree.display());
    let head = read(&found.admin.join(HEAD)).ok_or_else(broken)?;
    let head = String::from_utf8_lossy(&head).trim().to_string();
    if !pointing(&head) {
        return Err(broken());
    }
    let common = found.common.to_string_lossy();
    let put = |name: &str, bytes: &[u8]| replaced(at, name, (bytes, None));
    put(HEAD, format!("{head}\n").as_bytes())?;
    put("commondir", format!("{common}\n").as_bytes())?;
    for name in [INDEX, OWN] {
        moved((&found.admin, at), name)?;
    }
    let merging = read(&found.admin.join(MERGING)).unwrap_or_default();
    let merging = String::from_utf8_lossy(&merging).into_owned();
    if !merging.is_empty() && merging.lines().all(hash) {
        put(MERGING, merging.as_bytes())?;
    }
    Ok(())
}

pub fn unfiltered(programs: &Programs, path: &Path) -> Programs {
    let asked = ["config", "--null", "--get-regexp", FILTERS];
    let found = git(programs, path, &asked).unwrap_or_default();
    let mut pairs = Vec::new();
    for entry in found.split('\0') {
        let (key, value) = entry.split_once('\n').unwrap_or((entry, ""));
        if key.is_empty() || LARGE.iter().any(|known| value.starts_with(known)) {
            continue;
        }
        pairs.push((key.to_string(), String::new()));
        if let Some((driver, _)) = key.rsplit_once('.') {
            pairs.push((format!("{driver}.required"), "false".to_string()));
        }
    }
    programs.configured(&pairs)
}

fn task(path: &Path) -> bool {
    let above = path.ancestors().skip(1).take(2);
    let mut named = above.filter_map(Path::file_name);
    named.any(|name| name == toolbox::tasks::FOLDER)
}

impl Apart {
    pub fn open(programs: &Programs, path: &Path) -> Result<Apart, String> {
        let pointer = fs::symlink_metadata(path.join(POINTER));
        let whole = !pointer.is_ok_and(|found| found.is_file());
        if whole && !task(path) {
            return Ok(Apart {
                programs: unfiltered(programs, path),
                held: None,
            });
        }
        let found = linked(path).ok_or_else(|| {
            format!(
                "{} is no longer the worktree this task was given, so git does not run there",
                path.display()
            )
        })?;
        let at = private()?;
        laid(&at.0, &found, path)?;
        swept(&found.common.join(toolbox::tasks::LOGS));
        let own = |name: &str, path: &Path| (name.to_string(), path.to_string_lossy().into_owned());
        let programs = programs.with(vec![own("GIT_DIR", &at.0), own("GIT_WORK_TREE", path)]);
        Ok(Apart {
            programs: unfiltered(&programs, path),
            held: Some((at, found)),
        })
    }

    pub fn committed(&self) -> Result<(), String> {
        let Some((at, found)) = &self.held else {
            return Ok(());
        };
        for name in [INDEX, HEAD] {
            moved((&at.0, &found.admin), name)?;
        }
        for name in DONE {
            let _ = fs::remove_file(found.admin.join(name));
        }
        Ok(())
    }

    pub fn large(&self, path: &Path) -> bool {
        let key = ["config", "--get", "filter.lfs.clean"];
        let found = self.held.as_ref();
        found.is_some_and(|(_, found)| found.common.join("lfs").is_dir())
            && git(&self.programs, path, &key).is_ok()
    }
}

#[cfg(test)]
mod tests;
