use std::fs::{self, DirBuilder, File, OpenOptions};
use std::io::Write;
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use sys::calendar::civil_from_days;

const LARGEST: u64 = 1 << 20;
const DAY: i64 = 86_400;

pub fn path(home: &Path) -> PathBuf {
    home.join("logs").join("daemon.log")
}

pub fn open(home: &Path) -> Result<File, String> {
    opened(&path(home))
}

fn opened(path: &Path) -> Result<File, String> {
    let folder = path.parent().unwrap_or(path);
    DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(folder)
        .map_err(|e| format!("cannot create {}: {e}", folder.display()))?;
    OpenOptions::new()
        .append(true)
        .create(true)
        .mode(0o600)
        .open(path)
        .map_err(|e| format!("cannot write {}: {e}", path.display()))
}

pub(crate) fn append(path: &Path, line: &str) -> Result<(), String> {
    opened(path)?
        .write_all(format!("{line}\n").as_bytes())
        .map_err(|e| format!("cannot write {}: {e}", path.display()))
}

pub(crate) fn now() -> String {
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    stamp(since.map_or(0, |since| i64::try_from(since.as_secs()).unwrap_or(0)))
}

pub fn stamp(seconds: i64) -> String {
    let (year, month, day) = civil_from_days(seconds.div_euclid(DAY));
    let left = seconds.rem_euclid(DAY);
    let (hour, minute, second) = (left / 3600, left / 60 % 60, left % 60);
    format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}Z")
}

pub fn note(home: &Path, text: &str) {
    let path = path(home);
    if path.metadata().is_ok_and(|kept| kept.len() > LARGEST) {
        let _ = fs::rename(&path, path.with_extension("log.1"));
    }
    let line = text.replace(['\n', '\r'], " ");
    let _ = append(&path, &format!("{} [{}] {line}", now(), std::process::id()));
}

pub fn tail(home: &Path, most: usize) -> String {
    let text = fs::read(path(home)).unwrap_or_default();
    let text = String::from_utf8_lossy(&text);
    let lines: Vec<&str> = text.lines().collect();
    lines[lines.len().saturating_sub(most)..].join("\n")
}

#[cfg(test)]
mod tests;
