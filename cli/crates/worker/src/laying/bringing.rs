use super::settling::settled;
use super::{Listed, Place, meta, shown};
use std::fs;
use std::io;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Component, Path, PathBuf};
use toolbox::worktree::POINTER;

const GUARDED: &str = "objects/info";
const OWN: [&str; 3] = ["config.worktree", "commondir", "gitdir"];

fn clean(path: &Path) -> bool {
    let mut parts = path.components();
    let rooted = parts.next() == Some(Component::RootDir);
    rooted && parts.all(|part| matches!(part, Component::Normal(_)))
}

fn below<'a>(folder: &Path, path: &'a Path) -> Option<&'a Path> {
    let rest = path.strip_prefix(folder).ok()?;
    (!rest.as_os_str().is_empty()).then_some(rest)
}

impl Place {
    fn within(&self, path: &Path) -> Option<PathBuf> {
        if !clean(path) {
            return None;
        }
        let guarded = |common: &PathBuf| path.starts_with(common.join(GUARDED));
        if self.commons.iter().any(guarded) {
            return None;
        }
        let shared = self.gits().into_iter().map(PathBuf::from);
        let mut shared = shared.filter(|each| !self.admins.contains(each));
        if let Some(found) = shared.find(|each| below(each, path).is_some()) {
            return found.parent().map(Path::to_path_buf);
        }
        let own = |rest: &Path| OWN.iter().any(|name| rest == Path::new(name));
        let mut admins = self.admins.iter();
        if let Some(admin) = admins.find(|each| below(each, path).is_some_and(|rest| !own(rest))) {
            return Some(admin.clone());
        }
        let rest = below(&self.root, path)?;
        let pointer = rest.components().any(|part| part.as_os_str() == POINTER);
        (!pointer).then(|| self.root.clone())
    }
}

fn led(base: &Path, path: &Path) -> io::Result<()> {
    let parent = below(base, path).and_then(Path::parent);
    let mut at = base.to_path_buf();
    for part in parent.into_iter().flat_map(Path::components) {
        at.push(part);
        match fs::symlink_metadata(&at) {
            Ok(found) if found.is_dir() => {}
            Ok(_) => return Err(io::Error::other("a file stands where a folder should be")),
            Err(_) => fs::create_dir(&at)?,
        }
    }
    Ok(())
}

fn placed(from: &Path, base: &Path, to: &Path) -> io::Result<()> {
    led(base, to)?;
    let found = fs::symlink_metadata(from)?;
    if !found.file_type().is_symlink() {
        let mode = found.permissions().mode() & 0o777;
        fs::set_permissions(from, fs::Permissions::from_mode(mode))?;
    }
    fs::rename(from, to).or_else(|_| copied(from, to))
}

fn copied(from: &Path, to: &Path) -> io::Result<()> {
    let name = to.file_name().unwrap_or_default().to_string_lossy();
    let draft = to.with_file_name(format!(".{name}.{}.new", std::process::id()));
    let _ = fs::remove_file(&draft);
    match fs::symlink_metadata(from)?.file_type().is_symlink() {
        true => symlink(fs::read_link(from)?, &draft)?,
        false => fs::copy(from, &draft).map(|_| ())?,
    }
    fs::rename(&draft, to).inspect_err(|_| {
        let _ = fs::remove_file(&draft);
    })
}

fn members(staged: &Path, found: &mut Vec<PathBuf>) {
    for each in fs::read_dir(staged).into_iter().flatten().flatten() {
        match each.file_type() {
            Ok(kind) if kind.is_dir() => members(&each.path(), found),
            Ok(kind) if kind.is_file() || kind.is_symlink() => found.push(each.path()),
            _ => {}
        }
    }
}

fn untouched(files: &Listed, path: &Path) -> bool {
    files.get(&shown(path)) == meta(path).as_ref()
}

pub fn brought(place: &Place, staged: &Path, (files, gone): (&mut Listed, &str)) {
    let mut written = Vec::new();
    let mut all = Vec::new();
    members(staged, &mut all);
    for from in all {
        let Ok(rest) = from.strip_prefix(staged) else {
            continue;
        };
        let to = Path::new("/").join(rest);
        let base = place.within(&to).filter(|_| untouched(files, &to));
        if base.is_some_and(|base| placed(&from, &base, &to).is_ok())
            && let Some(meta) = meta(&to)
        {
            files.insert(shown(&to), meta);
            written.push(to);
        }
    }
    for name in gone.lines() {
        let path = Path::new(name);
        let ours = place.within(path).is_some_and(|base| {
            let tree = base == place.root || place.admins.contains(&base);
            tree && led(&base, path).is_ok()
        });
        if ours && untouched(files, path) && fs::remove_file(path).is_ok() {
            files.remove(name);
        }
    }
    settled(place, &written, files);
}

#[cfg(test)]
mod tests;
