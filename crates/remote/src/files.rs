use std::fs::{self, OpenOptions};
use std::io::{Read, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};

use json::Value;

use crate::value::{number, object, string, whole};

const KEY_BYTES: usize = 16;
const KEPT_WORKSPACES: usize = 20;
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

pub fn key(home: &Path) -> Result<String, String> {
    let path = ensure(home)?.join("key");
    if let Ok(kept) = fs::read_to_string(&path)
        && is_key(kept.trim())
    {
        return Ok(kept.trim().to_string());
    }
    let mut bytes = [0u8; KEY_BYTES];
    fs::File::open("/dev/urandom")
        .and_then(|mut random| random.read_exact(&mut bytes))
        .map_err(|e| format!("cannot read random bytes for the remote key: {e}"))?;
    let key: String = bytes.iter().map(|byte| format!("{byte:02x}")).collect();
    let _ = fs::remove_file(folder(home).join(PAIRED));
    private(&path, &key)?;
    Ok(key)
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
    text.len() == KEY_BYTES * 2 && text.bytes().all(|byte| byte.is_ascii_hexdigit())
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

pub fn save(home: &Path, name: &str, value: &Value) {
    if let Ok(folder) = ensure(home) {
        let _ = private(&folder.join(name), &value.to_json());
    }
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
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let path = std::env::temp_dir().join(format!("remote-files-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        path
    }

    #[test]
    fn the_key_is_made_once_kept_private_and_read_back() {
        let home = scratch("key");
        let first = key(&home).unwrap();
        assert!(is_key(&first));
        assert_eq!(key(&home).unwrap(), first);
        let mode = fs::metadata(folder(&home).join("key"))
            .unwrap()
            .permissions();
        assert_eq!(
            std::os::unix::fs::PermissionsExt::mode(&mode) & 0o777,
            0o600
        );
    }

    #[test]
    fn a_phone_stays_paired_until_a_new_key_is_made() {
        let home = scratch("paired");
        key(&home).unwrap();
        assert!(!paired(&home));
        pair(&home);
        key(&home).unwrap();
        assert!(paired(&home));
        fs::remove_file(folder(&home).join("key")).unwrap();
        key(&home).unwrap();
        assert!(!paired(&home));
    }

    #[test]
    fn keys_compare_whole() {
        assert!(same("abc", "abc"));
        assert!(!same("abc", "abd"));
        assert!(!same("abc", "ab"));
    }

    #[test]
    fn ports_and_workspaces_survive_a_restart() {
        let home = scratch("ports");
        let ports = Ports { phone: 1, agent: 2 };
        write_ports(&home, ports).unwrap();
        assert_eq!(read_ports(&home), Some(ports));
        let mut list = Vec::new();
        remember(&home, &mut list, "/a");
        remember(&home, &mut list, "/b");
        remember(&home, &mut list, "/a");
        assert_eq!(workspaces(&home), ["/a", "/b"]);
    }
}
