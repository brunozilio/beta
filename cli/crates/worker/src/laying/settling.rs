use super::{Listed, Place, meta, quiet, shown};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const INDEX: &str = "index";
const FILTERS: &str = r"^filter\..*\.(clean|smudge|process)$";
const NONE: i32 = 1;

fn unfiltered(tree: &Path) -> Option<Command> {
    let asked = ["config", "--null", "--name-only", "--get-regexp", FILTERS];
    let ran = quiet(tree).args(asked).output().ok()?;
    if !ran.status.success() && ran.status.code() != Some(NONE) {
        return None;
    }
    let names = String::from_utf8(ran.stdout).ok()?;
    let mut pairs = Vec::new();
    for name in names.split('\0').filter(|name| !name.is_empty()) {
        pairs.push((name.to_string(), ""));
        if let Some((driver, _)) = name.rsplit_once('.') {
            pairs.push((format!("{driver}.required"), "false"));
        }
    }
    let mut git = quiet(tree);
    git.env("GIT_CONFIG_COUNT", pairs.len().to_string());
    for (at, (name, value)) in pairs.iter().enumerate() {
        git.env(format!("GIT_CONFIG_KEY_{at}"), name);
        git.env(format!("GIT_CONFIG_VALUE_{at}"), value);
    }
    Some(git)
}

pub fn settled(place: &Place, written: &[PathBuf], files: &mut Listed) {
    for (tree, admin) in place.trees.iter().zip(&place.admins) {
        let index = admin.join(INDEX);
        let plain = fs::symlink_metadata(&index).is_ok_and(|found| found.is_file());
        if !plain || !written.contains(&index) {
            continue;
        }
        let Some(mut git) = unfiltered(tree) else {
            continue;
        };
        let _ = git.args(["update-index", "-q", "--refresh"]).output();
        if let Some(meta) = meta(&index) {
            files.insert(shown(&index), meta);
        }
    }
}
