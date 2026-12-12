use sdk::ports::{self, Entry};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::Path;

pub struct Files;

fn checked(path: &str) -> Result<&Path, String> {
    if path.is_empty() || path.contains('\0') {
        return Err("the path is empty or contains a NUL byte; give a real file path".to_string());
    }
    Ok(Path::new(path))
}

fn failed(action: &str, path: &str, error: &std::io::Error) -> String {
    format!("could not {action} {path}: {error}; check the path and its permissions")
}

fn parents(path: &Path, text: &str) -> Result<(), String> {
    match path.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => {
            fs::create_dir_all(parent).map_err(|error| failed("create the folder of", text, &error))
        }
        _ => Ok(()),
    }
}

impl ports::Files for Files {
    fn read(&self, path: &str) -> Result<String, String> {
        fs::read_to_string(checked(path)?).map_err(|error| failed("read", path, &error))
    }

    fn read_bytes(&self, path: &str) -> Result<Vec<u8>, String> {
        fs::read(checked(path)?).map_err(|error| failed("read", path, &error))
    }

    fn write(&self, path: &str, text: &str) -> Result<(), String> {
        let target = checked(path)?;
        parents(target, path)?;
        fs::write(target, text).map_err(|error| failed("write", path, &error))
    }

    fn write_private(&self, path: &str, text: &str) -> Result<(), String> {
        let target = checked(path)?;
        parents(target, path)?;
        let failure = |error: std::io::Error| failed("write", path, &error);
        let mut file = OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(true)
            .mode(0o600)
            .open(target)
            .map_err(failure)?;
        fs::set_permissions(target, fs::Permissions::from_mode(0o600)).map_err(failure)?;
        file.write_all(text.as_bytes()).map_err(failure)
    }

    fn write_bytes(&self, path: &str, bytes: &[u8]) -> Result<(), String> {
        let target = checked(path)?;
        parents(target, path)?;
        fs::write(target, bytes).map_err(|error| failed("write", path, &error))
    }

    fn append(&self, path: &str, text: &str) -> Result<(), String> {
        let target = checked(path)?;
        parents(target, path)?;
        OpenOptions::new()
            .create(true)
            .append(true)
            .open(target)
            .and_then(|mut file| file.write_all(text.as_bytes()))
            .map_err(|error| failed("append to", path, &error))
    }

    fn list(&self, folder: &str) -> Result<Vec<Entry>, String> {
        let base = checked(folder)?;
        let read = fs::read_dir(base).map_err(|error| failed("list", folder, &error))?;
        let mut entries: Vec<Entry> = read
            .flatten()
            .map(|entry| Entry {
                path: entry.path().to_string_lossy().into_owned(),
                folder: entry.path().is_dir(),
            })
            .collect();
        entries.sort_by(|a, b| a.path.cmp(&b.path));
        Ok(entries)
    }

    fn exists(&self, path: &str) -> bool {
        checked(path).is_ok_and(Path::exists)
    }

    fn remove(&self, path: &str) -> Result<(), String> {
        let target = checked(path)?;
        let result = if target.is_dir() {
            fs::remove_dir(target)
        } else {
            fs::remove_file(target)
        };
        result.map_err(|error| failed("remove", path, &error))
    }

    fn real(&self, path: &str) -> String {
        let target = Path::new(path);
        let mut missing = Vec::new();
        for known in target.ancestors() {
            if let Ok(real) = fs::canonicalize(known) {
                let rest = missing
                    .iter()
                    .rev()
                    .fold(real, |whole, name| whole.join(name));
                return rest.to_string_lossy().into_owned();
            }
            missing.extend(known.file_name());
        }
        path.to_string()
    }
}

#[cfg(test)]
mod tests;
