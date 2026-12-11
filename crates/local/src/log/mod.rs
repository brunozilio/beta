mod exchange;
mod redact;

pub use exchange::Exchange;

use std::fs::OpenOptions;
use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

const MOST_BYTES: u64 = 10 * 1024 * 1024;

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

    fn rotate(&self) {
        let full = std::fs::metadata(&self.path).is_ok_and(|found| found.len() > MOST_BYTES);
        if full {
            let older = format!("{}.1", self.path.display());
            let _ = std::fs::rename(&self.path, older);
        }
    }
}

fn block(stamp: &str, level: Level, lines: &[String]) -> String {
    let mut text = String::new();
    for (at, line) in lines.iter().enumerate() {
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
mod tests {
    use super::*;
    use crate::testing::Folder;
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn a_level_is_read_by_its_name_in_any_case_and_anything_else_says_what_to_set() {
        assert_eq!(Level::named(" Debug "), Ok(Level::Debug));
        assert_eq!(Level::named("INFO"), Ok(Level::Info));
        assert_eq!(Level::named("error"), Ok(Level::Error));
        assert_eq!(Level::named(""), Ok(Level::Off));
        let refused = Level::named("verbose").unwrap_err();
        assert!(refused.contains(&variable()), "{refused}");
        assert!(refused.contains("verbose") && refused.contains("off, error, info or debug"));
    }

    #[test]
    fn a_log_takes_its_own_level_and_the_ones_above_it() {
        let log = Log::new(Level::Info, PathBuf::from("/nowhere"));
        assert!(log.takes(Level::Error) && log.takes(Level::Info));
        assert!(!log.takes(Level::Debug) && !log.takes(Level::Off));
    }

    #[test]
    fn a_written_entry_is_one_stamped_block_in_a_file_only_its_owner_reads() {
        let folder = Folder::new("log");
        let path = Path::new(&folder.text()).join("beta.log");
        let log = Log::new(Level::Debug, path.clone());
        log.write(Level::Info, &["first".to_string(), "second".to_string()]);
        log.write(Level::Debug, &["third".to_string()]);
        let text = std::fs::read_to_string(&path).unwrap();
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines.len(), 3, "{text}");
        assert!(lines[0].ends_with(&format!("{} info  first", std::process::id())));
        assert!(lines[0].starts_with("20") && lines[0].contains('T'));
        assert_eq!(lines[1], "    second");
        assert!(lines[2].ends_with("debug third"));
        let mode = std::fs::metadata(&path).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
    }

    #[test]
    fn a_full_log_moves_aside_before_the_next_entry() {
        let folder = Folder::new("rotate");
        let path = Path::new(&folder.text()).join("beta.log");
        std::fs::write(&path, vec![b'x'; usize::try_from(MOST_BYTES).unwrap() + 1]).unwrap();
        Log::new(Level::Error, path.clone()).write(Level::Error, &["fresh".to_string()]);
        assert!(
            std::fs::read_to_string(&path)
                .unwrap()
                .ends_with("error fresh\n")
        );
        let older = std::fs::metadata(format!("{}.1", path.display())).unwrap();
        assert_eq!(older.len(), MOST_BYTES + 1);
    }

    #[test]
    fn a_log_below_its_level_writes_nothing() {
        let folder = Folder::new("quiet");
        let path = Path::new(&folder.text()).join("beta.log");
        Log::new(Level::Error, path.clone()).write(Level::Info, &["skipped".to_string()]);
        assert!(!path.exists());
    }
}
