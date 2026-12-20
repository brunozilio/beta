mod exchange;
mod redact;

pub use exchange::Exchange;

use std::fs::OpenOptions;
use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const MOST_BYTES: u64 = 10 * 1024 * 1024;
const STALE: Duration = Duration::from_secs(60);

static LOG: OnceLock<Log> = OnceLock::new();

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    Off,
    Error,
    Info,
    Debug,
}

impl Level {
    pub fn named(text: &str) -> Result<Level, String> {
        match text.trim().to_ascii_lowercase().as_str() {
            "" | "off" => Ok(Level::Off),
            "error" => Ok(Level::Error),
            "info" => Ok(Level::Info),
            "debug" => Ok(Level::Debug),
            _ => Err(format!(
                "{} cannot be {}; set it to off, error, info or debug",
                variable(),
                text.trim()
            )),
        }
    }

    fn word(self) -> &'static str {
        match self {
            Level::Off => "off",
            Level::Error => "error",
            Level::Info => "info",
            Level::Debug => "debug",
        }
    }
}

pub fn variable() -> String {
    sys::brand::variable("LOG_LEVEL")
}

struct Log {
    level: Level,
    path: PathBuf,
    held: Mutex<()>,
}

pub fn start(home: &str, asked: &str) -> Result<(), String> {
    let level = Level::named(asked)?;
    if level == Level::Off {
        return Ok(());
    }
    let folder = Path::new(home).join("logs");
    crate::private_folder(&folder)?;
    let path = folder.join(format!("{}.log", sys::brand::name()));
    let _ = LOG.set(Log::new(level, path));
    Ok(())
}

pub fn enabled(level: Level) -> bool {
    LOG.get().is_some_and(|log| log.takes(level))
}

pub fn write(level: Level, lines: &[String]) {
    if let Some(log) = LOG.get() {
        log.write(level, lines);
    }
}

impl Log {
    fn new(level: Level, path: PathBuf) -> Log {
        Log {
            level,
            path,
            held: Mutex::new(()),
        }
    }

    fn takes(&self, level: Level) -> bool {
        level != Level::Off && level <= self.level
    }

    fn write(&self, level: Level, lines: &[String]) {
        if !self.takes(level) || lines.is_empty() {
            return;
        }
        let _held = self.held.lock().unwrap_or_else(|held| held.into_inner());
        self.rotate();
        let text = block(&stamp(), level, lines);
        let file = OpenOptions::new()
            .append(true)
            .create(true)
            .mode(0o600)
            .open(&self.path);
        if let Ok(mut file) = file {
            let _ = file.write_all(text.as_bytes());
        }
    }

    fn full(&self) -> bool {
        std::fs::metadata(&self.path).is_ok_and(|found| found.len() > MOST_BYTES)
    }

    fn rotate(&self) {
        if !self.full() {
            return;
        }
        let lock = format!("{}.lock", self.path.display());
        let taken = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&lock);
        if taken.is_err() {
            release_stale(&lock);
            return;
        }
        if self.full() {
            let older = format!("{}.1", self.path.display());
            let _ = std::fs::rename(&self.path, older);
        }
        let _ = std::fs::remove_file(&lock);
    }
}

fn release_stale(lock: &str) {
    let age = std::fs::metadata(lock)
        .and_then(|found| found.modified())
        .ok()
        .and_then(|modified| modified.elapsed().ok());
    if age.is_some_and(|age| age > STALE) {
        let _ = std::fs::remove_file(lock);
    }
}

fn block(stamp: &str, level: Level, lines: &[String]) -> String {
    let mut text = String::new();
    for (at, line) in lines.iter().enumerate() {
        let line = neutral(line);
        match at {
            0 => text.push_str(&format!(
                "{stamp} {} {:<5} {line}\n",
                std::process::id(),
                level.word()
            )),
            _ => text.push_str(&format!("    {line}\n")),
        }
    }
    text
}

fn neutral(line: &str) -> String {
    let shown = |each: char| match each {
        '\t' => each,
        _ if each.is_control() => '?',
        _ => each,
    };
    line.chars().map(shown).collect()
}

fn stamp() -> String {
    let since = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    let seconds = i64::try_from(since.as_secs()).unwrap_or(0);
    let (year, month, day) = sys::calendar::civil_from_days(seconds.div_euclid(86_400));
    let within = seconds.rem_euclid(86_400);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}.{:03}Z",
        within / 3600,
        within / 60 % 60,
        within % 60,
        since.subsec_millis()
    )
}

#[cfg(test)]
mod tests;
