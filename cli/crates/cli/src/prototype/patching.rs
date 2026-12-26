use super::copying::{Skips, copied};
use local::beneath;
use std::collections::BTreeSet;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use toolbox::prototype::PATCH;

const GIT: &str = "git";
const BASE: &str = "base";
const STAGED: &str = "staged";
const TREE: &str = "tree";
const QUIET: [&str; 10] = [
    "-c",
    "core.fsmonitor=false",
    "-c",
    "core.hooksPath=/dev/null",
    "-c",
    "core.safecrlf=false",
    "-c",
    "gc.auto=0",
    "-c",
    "core.compression=0",
];
const DIFF: [&str; 8] = [
    "diff",
    "--binary",
    "--no-color",
    "--no-ext-diff",
    "--no-textconv",
    "--no-renames",
    "--src-prefix=a/",
    "--dst-prefix=b/",
];

pub struct Kept(PathBuf);

fn failed(error: impl std::fmt::Display) -> String {
    format!("cannot read what the prototype changed: {error}")
}

fn parted(out: &[u8]) -> impl Iterator<Item = String> {
    let names = out.split(|byte| *byte == 0).filter(|name| !name.is_empty());
    names.filter_map(|name| std::str::from_utf8(name).ok().map(str::to_string))
}

impl Kept {
    pub fn at(folder: PathBuf) -> Kept {
        Kept(folder)
    }

    fn git(&self, tree: &Path) -> Command {
        let mut git = Command::new(GIT);
        git.env_clear()
            .env("PATH", std::env::var_os("PATH").unwrap_or_default())
            .env("LC_ALL", "C")
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_DIR", self.0.join(GIT))
            .env("GIT_WORK_TREE", tree)
            .current_dir(&self.0)
            .stdin(Stdio::null())
            .args(QUIET);
        git
    }

    fn ran(&self, tree: &Path, words: &[&str]) -> Result<Vec<u8>, String> {
        let ran = self.git(tree).args(words).output().map_err(failed)?;
        match ran.status.success() {
            true => Ok(ran.stdout),
            false => Err(failed(String::from_utf8_lossy(&ran.stderr).trim())),
        }
    }

    fn taken(&self, tree: &Path) -> Result<String, String> {
        let _ = fs::remove_file(self.0.join(GIT).join("index"));
        let whole = tree.to_string_lossy();
        self.ran(tree, &["-C", &whole, "add", "--all", "--force", "."])?;
        let named = self.ran(tree, &["write-tree"])?;
        Ok(String::from_utf8_lossy(&named).trim().to_string())
    }

    fn base(&self) -> Option<String> {
        fs::read_to_string(self.0.join(TREE)).ok()
    }

    pub fn stands(&self, copy: &Path) -> bool {
        copy.is_dir() && self.base().is_some()
    }

    pub fn foreign(&self, copy: &Path) -> bool {
        !self.0.exists() && fs::symlink_metadata(copy).is_ok()
    }

    pub fn begins(&self, tree: &Path, copy: &Path) -> Result<(), String> {
        self.forgets(copy)?;
        beneath::folder(&self.0).map_err(failed)?;
        let done = self.copied((tree, copy));
        if done.is_err() {
            let _ = self.forgets(copy);
        }
        done
    }

    fn copied(&self, (tree, copy): (&Path, &Path)) -> Result<(), String> {
        let base = self.0.join(BASE);
        let names = worker::laying::tracked(tree)?;
        copied(&names, (tree, &base), &Skips::default())?;
        self.ran(&base, &["init", "--quiet", "--template="])?;
        let named = self.taken(&base)?;
        copied(&names, (&base, copy), &Skips::default())?;
        let _ = fs::remove_dir_all(&base);
        fs::write(self.0.join(TREE), named).map_err(failed)
    }

    fn forgets(&self, copy: &Path) -> Result<(), String> {
        let gone = |path: &Path| {
            beneath::removed(path)
                .map_err(|error| format!("cannot remove {}: {error}", path.display()))
        };
        gone(copy)?;
        gone(&self.0)
    }

    fn names(&self, copy: &Path, base: &str) -> Result<Vec<String>, String> {
        let _ = fs::remove_file(self.0.join(GIT).join("index"));
        let whole = copy.to_string_lossy();
        let list = ["-C", &whole, "ls-files", "-z", "--others"];
        let fresh = self.ran(copy, &[&list[..], &["--exclude-standard"]].concat())?;
        let known = self.ran(copy, &["ls-tree", "-rz", "--name-only", base])?;
        let all: BTreeSet<String> = parted(&fresh).chain(parted(&known)).collect();
        Ok(all.into_iter().collect())
    }

    pub fn patch(&self, copy: &Path, switch: &str) -> Result<Vec<u8>, String> {
        let base = self
            .base()
            .ok_or("there is no copy yet; call prepare first")?;
        let staged = self.0.join(STAGED);
        let cleared = || beneath::removed(&staged).map_err(failed);
        cleared()?;
        let names = self.names(copy, &base)?;
        let skips = Skips(vec![".git", switch]);
        let now = copied(&names, (copy, &staged), &skips).and_then(|()| self.taken(&staged));
        cleared()?;
        self.told((&base, &now?))
    }

    fn told(&self, (base, now): (&str, &str)) -> Result<Vec<u8>, String> {
        let mut git = self.git(&self.0);
        git.args(DIFF).args([base, now]);
        let git = git.stdout(Stdio::piped()).stderr(Stdio::null());
        let mut child = git.spawn().map_err(failed)?;
        let mut bytes = Vec::new();
        if let Some(output) = child.stdout.take() {
            let read = output.take(PATCH + 1).read_to_end(&mut bytes);
            read.map_err(failed)?;
        }
        let whole = child.wait().is_ok_and(|status| status.success());
        match bytes.len() as u64 {
            size if size > PATCH => Err(
                "the prototype changes more than 1 MB; keep to the files of the screen and leave out what is generated"
                    .to_string(),
            ),
            _ if !whole => Err(failed("git stopped")),
            0 => Err("the copy is the same as the project; write the options in it first".to_string()),
            _ => Ok(bytes),
        }
    }
}

#[cfg(test)]
mod tests;
