use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use encoding::base64;

const OFF: &str = "off";
const KEY: &str = "key";
const WEB: &str = "web";
const PORT: &str = "port";
const EXTENSION: &str = "extension";

static HERE: OnceLock<Home> = OnceLock::new();

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Home {
    folder: PathBuf,
    lent: bool,
}

pub fn configure(home: Home) {
    let _ = HERE.set(home);
}

pub fn here() -> Result<Home, String> {
    let home = HERE.get().cloned();
    home.ok_or_else(|| "the browser has no settings folder; start the program again".to_string())
}

pub fn enabled() -> bool {
    crate::relayed::fallback().is_some() || here().is_ok_and(|home| home.enabled())
}

impl Home {
    pub fn own(home: &Path) -> Home {
        Home {
            folder: home.join("browser"),
            lent: false,
        }
    }

    pub fn lent(person: &Path) -> Home {
        Home {
            folder: person.join("browser"),
            lent: true,
        }
    }

    pub fn is_lent(&self) -> bool {
        self.lent
    }

    pub(crate) fn path(&self) -> &Path {
        &self.folder
    }

    pub fn extension(&self) -> PathBuf {
        self.folder.join(EXTENSION)
    }

    pub fn enabled(&self) -> bool {
        self.on_the_web() || self.extension().join("manifest.json").is_file()
    }

    pub fn on_the_web(&self) -> bool {
        self.folder.join(WEB).is_file()
    }

    pub(crate) fn put_on_the_web(&self) -> Result<(), String> {
        write_private(&self.folder.join(WEB), b"")
    }

    pub fn paused(&self) -> bool {
        self.folder.join(OFF).is_file()
    }

    pub(crate) fn pause(&self, off: bool) -> Result<(), String> {
        let path = self.folder.join(OFF);
        let done = match off {
            true => return write_private(&path, b""),
            false => fs::remove_file(&path),
        };
        match done {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
                Err(format!("{}: {error}", path.display()))
            }
            _ => Ok(()),
        }
    }

    pub(crate) fn port(&self) -> Option<u16> {
        let kept = fs::read_to_string(self.folder.join(PORT)).ok()?;
        kept.trim().parse().ok()
    }

    pub(crate) fn keep_port(&self, port: u16) -> Result<(), String> {
        write_private(&self.folder.join(PORT), port.to_string().as_bytes())
    }

    pub(crate) fn kept_secret(&self) -> Option<Vec<u8>> {
        let kept = fs::read_to_string(self.folder.join(KEY)).ok()?;
        let key = base64::decode(kept.trim()).ok()?;
        (key.len() == 32).then_some(key)
    }

    pub(crate) fn secret(&self) -> Result<Vec<u8>, String> {
        if let Some(key) = self.kept_secret() {
            return Ok(key);
        }
        let key = random(32)?;
        write_private(&self.folder.join(KEY), base64::encode(&key).as_bytes())?;
        Ok(key)
    }
}

fn random(count: usize) -> Result<Vec<u8>, String> {
    let mut bytes = vec![0u8; count];
    fs::File::open("/dev/urandom")
        .and_then(|mut source| source.read_exact(&mut bytes))
        .map_err(|e| format!("cannot read /dev/urandom for the browser key: {e}"))?;
    Ok(bytes)
}

pub(crate) fn write_private(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let failed = |e: std::io::Error| format!("{}: {e}", path.display());
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
    }
    let mut file = private().open(path).map_err(failed)?;
    restrict(path)?;
    file.write_all(bytes).map_err(failed)
}

#[cfg(unix)]
fn private() -> fs::OpenOptions {
    use std::os::unix::fs::OpenOptionsExt;
    let mut options = fs::OpenOptions::new();
    options.write(true).create(true).truncate(true).mode(0o600);
    options
}

#[cfg(not(unix))]
fn private() -> fs::OpenOptions {
    let mut options = fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    options
}

#[cfg(unix)]
pub(crate) fn restrict(path: &Path) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(0o600))
        .map_err(|e| format!("{}: {e}", path.display()))
}

#[cfg(not(unix))]
pub(crate) fn restrict(_path: &Path) -> Result<(), String> {
    Ok(())
}

#[cfg(test)]
mod tests;
