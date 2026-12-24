use crate::app::plugins::fetch::release;
use board::{Latest, Updates};
use std::fs::OpenOptions;
use std::path::{Path, PathBuf};

const UNITS: &str = "/etc/systemd/system";
const KEPT: &str = "/var/lib";
const ASK: &str = "ask";
const KINDS: [&str; 3] = ["feat", "fix", "perf"];
const MOST: usize = 6;
const LONGEST: usize = 160;

pub struct Releases {
    unit: PathBuf,
    ask: PathBuf,
}

fn repository() -> Option<(&'static str, &'static str)> {
    env!("CARGO_PKG_REPOSITORY")
        .strip_prefix("https://github.com/")?
        .split_once('/')
}

fn news(notes: &str) -> Vec<String> {
    let said = |line: &str| {
        let subject = line.trim().strip_prefix("- ")?;
        let (kind, text) = subject.split_once(": ")?;
        let kind = kind.split(['(', '!']).next()?;
        let mut letters = text.chars();
        let first = letters.next()?.to_uppercase();
        let text: String = first.chain(letters).take(LONGEST).collect();
        KINDS.contains(&kind).then_some(text)
    };
    notes.lines().filter_map(said).take(MOST).collect()
}

impl Releases {
    pub fn here() -> Releases {
        Releases::at(Path::new(UNITS), Path::new(KEPT))
    }

    fn at(units: &Path, kept: &Path) -> Releases {
        let name = format!("{}-update", sys::brand::name());
        Releases {
            unit: units.join(format!("{name}.path")),
            ask: kept.join(name).join(ASK),
        }
    }
}

impl Updates for Releases {
    fn current(&self) -> String {
        env!("CARGO_PKG_VERSION").to_string()
    }

    fn newest(&self) -> Result<Latest, String> {
        let from = repository().ok_or("this program does not know where its releases are")?;
        let found = release::found(&local::http::Http, from, None)?;
        found
            .map(|release| Latest {
                news: news(&release.notes),
                tag: release.tag,
            })
            .ok_or_else(|| "there is no release yet".to_string())
    }

    fn ready(&self) -> bool {
        self.unit.is_file() && self.ask.is_file()
    }

    fn ask(&self) -> Result<(), String> {
        let opened = OpenOptions::new().write(true).open(&self.ask);
        opened
            .map(|_| ())
            .map_err(|error| format!("cannot ask for the update: {error}"))
    }
}

#[cfg(test)]
mod tests;
