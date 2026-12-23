use crate::app::plugins::fetch::release;
use board::Updates;
use std::fs::OpenOptions;
use std::path::{Path, PathBuf};

const UNITS: &str = "/etc/systemd/system";
const KEPT: &str = "/var/lib";
const ASK: &str = "ask";

pub struct Releases {
    unit: PathBuf,
    ask: PathBuf,
}

fn repository() -> Option<(&'static str, &'static str)> {
    env!("CARGO_PKG_REPOSITORY")
        .strip_prefix("https://github.com/")?
        .split_once('/')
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

    fn newest(&self) -> Result<String, String> {
        let from = repository().ok_or("this program does not know where its releases are")?;
        let found = release::found(&local::http::Http, from, None)?;
        found
            .map(|release| release.tag)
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
