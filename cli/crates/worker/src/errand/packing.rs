use crate::archive::member;
use crate::relay::random;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};

pub(super) const GONE: &str = ".sync/gone";
const SENT: &str = ".sync/sent";
const LONGEST: usize = 300;

pub(super) fn last(said: &[u8]) -> String {
    let said = String::from_utf8_lossy(said);
    let line = said.lines().rev().find(|line| !line.trim().is_empty());
    line.unwrap_or("it said nothing")
        .chars()
        .take(LONGEST)
        .collect()
}

pub(super) struct Staged(pub PathBuf);

impl Staged {
    pub fn new(beside: &Path) -> io::Result<Staged> {
        let name = random().map_err(io::Error::other)?;
        let name = name.get(..16).unwrap_or(&name);
        let folder = beside.with_extension(format!("{name}.staged"));
        fs::create_dir_all(&folder)?;
        Ok(Staged(folder))
    }
}

impl Drop for Staged {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

pub(super) fn headed((sent, gone): (&[&String], &[&String])) -> Vec<u8> {
    let lines = |names: &[&String]| {
        let each = names.iter().map(|each| format!("{each}\n"));
        each.collect::<String>().into_bytes()
    };
    let mut head = member(GONE, &lines(gone));
    head.extend(member(SENT, &lines(sent)));
    head
}

pub(super) fn packed(staged: &Staged, sent: &[&String]) -> io::Result<Child> {
    let members = sent.iter().map(|each| each.trim_start_matches('/'));
    let list = staged.0.join("members");
    fs::write(&list, members.collect::<Vec<_>>().join("\0"))?;
    Command::new("tar")
        .args(["-cf", "-", "--null", "-T"])
        .arg(&list)
        .current_dir("/")
        .env("COPYFILE_DISABLE", "1")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
}
