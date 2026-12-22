use super::Sandbox;
use super::linked::mounted;
use super::places::{HOME, under, unique};
use std::fs;
use std::io;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

const FOLDER: &str = "sandbox";
const ROOT: &str = "root";
const NOBODY: &str = "nobody";
const NONE: u32 = 65534;

fn known(id: u32) -> &'static str {
    match id {
        0 => ROOT,
        NONE => NOBODY,
        _ => sys::brand::name(),
    }
}

pub(super) fn people(uid: u32, gid: u32) -> String {
    let others = [(0, "/root"), (NONE, "/nonexistent")].into_iter();
    let others = others.filter(|(id, _)| *id != uid);
    let others = others.map(|(id, home)| (id, id, home));
    let line = |(uid, gid, home): (u32, u32, &str)| {
        let name = known(uid);
        format!("{name}:x:{uid}:{gid}:{name}:{home}:/bin/sh\n")
    };
    others.chain([(uid, gid, HOME)]).map(line).collect()
}

pub(super) fn groups(gid: u32) -> String {
    let others = [0, NONE].into_iter().filter(|id| *id != gid);
    let line = |gid: u32| format!("{}:x:{gid}:\n", known(gid));
    others.chain([gid]).map(line).collect()
}

fn written(file: &Path, text: &str) -> io::Result<()> {
    if fs::read_to_string(file).is_ok_and(|kept| kept == text) {
        return Ok(());
    }
    let draft = file.with_extension(unique().map_err(io::Error::other)?);
    fs::write(&draft, text)?;
    fs::set_permissions(&draft, fs::Permissions::from_mode(0o644))?;
    fs::rename(&draft, file)
}

fn kept(home: &Path, (uid, gid): (u32, u32)) -> io::Result<PathBuf> {
    let folder = fs::canonicalize(home)?
        .join(FOLDER)
        .join(format!("{uid}-{gid}"));
    fs::create_dir_all(&folder)?;
    written(&folder.join("passwd"), &people(uid, gid))?;
    written(&folder.join("group"), &groups(gid))?;
    Ok(folder)
}

impl Sandbox {
    pub(super) fn identified(&self, owner: (u32, u32)) -> Vec<String> {
        let home = self.hidden.first();
        let Some(folder) = home.and_then(|home| kept(Path::new(home), owner).ok()) else {
            return Vec::new();
        };
        let given = |target: &String| {
            let brought = &self.settings.mounts;
            !brought.iter().any(|each| under(each, target))
        };
        let targets = ["passwd", "group"].map(|name| (name, format!("/etc/{name}")));
        let targets = targets.into_iter().filter(|(_, target)| given(target));
        let mounts =
            targets.map(|(name, target)| mounted(&folder.join(name), Path::new(&target), true));
        mounts.filter_map(Result::ok).collect()
    }
}

#[cfg(test)]
mod tests;
