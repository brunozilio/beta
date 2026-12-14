use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use encoding::base64;

pub const PORT: u16 = 47_475;
const OFF: &str = "off";

static HOME: OnceLock<PathBuf> = OnceLock::new();

pub fn configure(home: &Path) {
    let _ = HOME.set(home.join("browser"));
}

const FILES: [(&str, &str); 13] = [
    ("manifest.json", include_str!("../extension/manifest.json")),
    ("config.js", include_str!("../extension/config.js")),
    (
        "shell/worker.js",
        include_str!("../extension/shell/worker.js"),
    ),
    (
        "shell/bridge.js",
        include_str!("../extension/shell/bridge.js"),
    ),
    (
        "shell/identity.js",
        include_str!("../extension/shell/identity.js"),
    ),
    ("shell/ask.js", include_str!("../extension/shell/ask.js")),
    (
        "shell/offscreen.html",
        include_str!("../extension/shell/offscreen.html"),
    ),
    (
        "shell/offscreen.js",
        include_str!("../extension/shell/offscreen.js"),
    ),
    (
        "shell/sandbox.html",
        include_str!("../extension/shell/sandbox.html"),
    ),
    (
        "shell/sandbox.js",
        include_str!("../extension/shell/sandbox.js"),
    ),
    ("ui/ask.html", include_str!("../extension/ui/ask.html")),
    ("ui/ask.js", include_str!("../extension/ui/ask.js")),
    ("ui/style.css", include_str!("../extension/ui/style.css")),
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Installed {
    pub folder: PathBuf,
    pub written: usize,
    pub build: String,
}

pub fn home() -> Result<PathBuf, String> {
    let home = HOME.get().cloned();
    home.ok_or_else(|| "the browser has no settings folder; start the program again".to_string())
}

pub fn folder() -> Result<PathBuf, String> {
    Ok(home()?.join("extension"))
}

pub fn enabled() -> bool {
    folder().is_ok_and(|folder| folder.join("manifest.json").is_file())
}

pub fn paused() -> bool {
    home().is_ok_and(|home| marked(&home))
}

pub fn pause(off: bool) -> Result<(), String> {
    mark(&home()?, off)
}

fn marked(home: &Path) -> bool {
    home.join(OFF).is_file()
}

fn mark(home: &Path, off: bool) -> Result<(), String> {
    let path = home.join(OFF);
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

pub fn install_now() -> Result<Installed, String> {
    install(&folder()?, PORT, &secret()?)
}

pub fn secret() -> Result<Vec<u8>, String> {
    let path = home()?.join("key");
    if let Ok(text) = fs::read_to_string(&path)
        && let Ok(key) = base64::decode(text.trim())
        && key.len() == 32
    {
        return Ok(key);
    }
    let key = random(32)?;
    write_private(&path, base64::encode(&key).as_bytes())?;
    Ok(key)
}

fn random(count: usize) -> Result<Vec<u8>, String> {
    let mut bytes = vec![0u8; count];
    fs::File::open("/dev/urandom")
        .and_then(|mut source| source.read_exact(&mut bytes))
        .map_err(|e| format!("cannot read /dev/urandom for the browser key: {e}"))?;
    Ok(bytes)
}

fn write_private(path: &Path, bytes: &[u8]) -> Result<(), String> {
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
fn restrict(path: &Path) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(0o600))
        .map_err(|e| format!("{}: {e}", path.display()))
}

#[cfg(not(unix))]
fn restrict(_path: &Path) -> Result<(), String> {
    Ok(())
}

pub fn install(folder: &Path, port: u16, key: &[u8]) -> Result<Installed, String> {
    let rendered = rendered(port, &base64::encode(key));
    let build = fingerprint(&rendered);
    let mut written = 0;
    for (path, text) in rendered {
        let target = folder.join(path);
        let text = text.replace("{{BUILD}}", &build);
        if fs::read_to_string(&target).is_ok_and(|current| current == text) {
            restrict(&target)?;
            continue;
        }
        write_private(&target, text.as_bytes())?;
        written += 1;
    }
    Ok(Installed {
        folder: folder.to_path_buf(),
        written,
        build,
    })
}

fn rendered(port: u16, key: &str) -> Vec<(&'static str, String)> {
    FILES
        .iter()
        .map(|(path, source)| {
            let text = source
                .replace("{{NAME}}", &toolbox::brand::title())
                .replace("{{PORT}}", &port.to_string())
                .replace("{{LOGIC_KEY}}", key)
                .replace("{{VERSION}}", env!("CARGO_PKG_VERSION"));
            (*path, text)
        })
        .collect()
}

pub fn fingerprint(files: &[(&str, String)]) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut feed = |bytes: &[u8]| {
        for byte in bytes {
            hash = (hash ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3);
        }
    };
    for (path, text) in files {
        feed(path.as_bytes());
        feed(&[0]);
        feed(text.as_bytes());
        feed(&[0]);
    }
    format!("{hash:016x}")
}

#[cfg(test)]
mod tests;
