use std::fs::{self, OpenOptions};
use std::io::{Read, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant};

use json::Value;

use crate::value::{number, object, string, whole};

const KEY_BYTES: usize = 16;
const SECRET_BYTES: usize = 32;
const KEPT_WORKSPACES: usize = 20;
const HOLD_WAIT: Duration = Duration::from_secs(5);
const HOLD_POLL: Duration = Duration::from_millis(50);
const PAIRED: &str = "paired";

pub fn folder(home: &Path) -> PathBuf {
    home.join("remote")
}

fn private(path: &Path, text: &str) -> Result<(), String> {
    let mut file = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(path)
        .map_err(|e| format!("cannot write {}: {e}", path.display()))?;
    file.write_all(text.as_bytes())
        .map_err(|e| format!("cannot write {}: {e}", path.display()))
}

fn ensure(home: &Path) -> Result<PathBuf, String> {
    let folder = folder(home);
    fs::create_dir_all(&folder).map_err(|e| format!("cannot create {}: {e}", folder.display()))?;
    Ok(folder)
}

pub fn prepare(home: &Path) -> Result<(), String> {
    ensure(home).map(|_| ())
}

fn random(bytes: usize) -> Result<String, String> {
    let mut read = vec![0u8; bytes];
    fs::File::open("/dev/urandom")
        .and_then(|mut random| random.read_exact(&mut read))
        .map_err(|e| format!("cannot read random bytes for the remote key: {e}"))?;
    Ok(read.iter().map(|byte| format!("{byte:02x}")).collect())
}

fn hex(text: &str, bytes: usize) -> bool {
    text.len() == bytes * 2 && text.bytes().all(|byte| byte.is_ascii_hexdigit())
}

pub fn fresh_key() -> Result<String, String> {
    random(KEY_BYTES)
}

pub fn key(home: &Path) -> Result<String, String> {
    let path = ensure(home)?.join("key");
    if let Ok(kept) = fs::read_to_string(&path)
        && is_key(kept.trim())
    {
        return Ok(kept.trim().to_string());
    }
    let key = random(KEY_BYTES)?;
    let _ = fs::remove_file(folder(home).join(PAIRED));
    private(&path, &key)?;
    Ok(key)
}

fn kept_secret(path: &Path) -> Option<String> {
    let kept = fs::read_to_string(path).ok()?;
    hex(kept.trim(), SECRET_BYTES).then(|| kept.trim().to_string())
}

pub fn secret(home: &Path) -> Result<String, String> {
    let path = ensure(home)?.join("secret");
    if let Some(kept) = kept_secret(&path) {
        return Ok(kept);
    }
    let made = random(SECRET_BYTES)?;
    let draft = path.with_extension(&made[..KEY_BYTES]);
    private(&draft, &made)?;
    let _ = fs::hard_link(&draft, &path);
    let _ = fs::remove_file(&draft);
    kept_secret(&path).ok_or_else(|| {
        format!(
            "{} is not a remote secret; delete it and try again",
            path.display()
        )
    })
}

pub fn paired(home: &Path) -> bool {
    folder(home).join(PAIRED).exists()
}

pub fn pair(home: &Path) {
    if paired(home) {
        return;
    }
    if let Ok(folder) = ensure(home) {
        let _ = private(&folder.join(PAIRED), "");
    }
}

pub fn is_key(text: &str) -> bool {
    hex(text, KEY_BYTES)
}

pub fn same(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ports {
    pub phone: u16,
    pub agent: u16,
}

pub fn hold(home: &Path) -> Result<Option<fs::File>, String> {
    let path = ensure(home)?.join("daemon.lock");
    let refused = |e: &dyn std::fmt::Display| format!("cannot lock {}: {e}", path.display());
    let file = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .mode(0o600)
        .open(&path)
        .map_err(|e| refused(&e))?;
    let start = Instant::now();
    loop {
        match file.try_lock() {
            Ok(()) => return Ok(Some(file)),
            Err(fs::TryLockError::WouldBlock) if start.elapsed() < HOLD_WAIT => {
                thread::sleep(HOLD_POLL);
            }
            Err(fs::TryLockError::WouldBlock) => return Ok(None),
            Err(fs::TryLockError::Error(e)) => return Err(refused(&e)),
        }
    }
}

pub fn write_ports(home: &Path, ports: Ports) -> Result<(), String> {
    let value = object(vec![
        ("phone", number(u64::from(ports.phone))),
        ("agent", number(u64::from(ports.agent))),
    ]);
    private(&ensure(home)?.join("daemon.json"), &value.to_json())
}

pub fn read_ports(home: &Path) -> Option<Ports> {
    let text = fs::read_to_string(folder(home).join("daemon.json")).ok()?;
    let value = json::parse(&text).ok()?;
    let port = |key| whole(&value, key).and_then(|port| u16::try_from(port).ok());
    Some(Ports {
        phone: port("phone")?,
        agent: port("agent")?,
    })
}

pub fn forget_ports(home: &Path) {
    let _ = fs::remove_file(folder(home).join("daemon.json"));
}

pub fn load(home: &Path, name: &str) -> Value {
    let text = fs::read_to_string(folder(home).join(name)).unwrap_or_default();
    json::parse(&text).unwrap_or(Value::Null)
}

pub fn store(home: &Path, name: &str, value: &Value) -> Result<(), String> {
    let path = ensure(home)?.join(name);
    let draft = path.with_extension(fresh_key()?);
    private(&draft, &value.to_json())?;
    fs::rename(&draft, &path).map_err(|e| {
        let _ = fs::remove_file(&draft);
        format!("cannot write {}: {e}", path.display())
    })
}

pub fn changing(home: &Path, name: &str) -> Result<fs::File, String> {
    let path = ensure(home)?.join(format!("{name}.lock"));
    let refused = |e: std::io::Error| format!("cannot lock {}: {e}", path.display());
    let file = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .mode(0o600)
        .open(&path)
        .map_err(refused)?;
    file.lock().map_err(refused)?;
    Ok(file)
}

pub fn save(home: &Path, name: &str, value: &Value) {
    let _ = store(home, name, value);
}

pub fn workspaces(home: &Path) -> Vec<String> {
    let value = load(home, "workspaces.json");
    let list = value.as_array().unwrap_or_default();
    list.iter()
        .filter_map(Value::as_str)
        .map(str::to_string)
        .collect()
}

pub fn remember(home: &Path, list: &mut Vec<String>, workspace: &str) {
    if workspace.is_empty() {
        return;
    }
    list.retain(|kept| kept != workspace);
    list.insert(0, workspace.to_string());
    list.truncate(KEPT_WORKSPACES);
    let value = Value::Array(list.iter().map(|path| string(path.as_str())).collect());
    save(home, "workspaces.json", &value);
}

#[cfg(test)]
mod tests;
