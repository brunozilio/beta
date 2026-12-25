mod alone;
mod held;
mod issued;
mod listed;
mod made;
mod real;
pub(crate) mod walk;
mod whole;

use sdk::ports::{self, Entry};
use std::fs;
use std::os::unix::fs::MetadataExt;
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

fn parents(path: &Path, judged: bool, text: &str) -> Result<(), String> {
    match path.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => made::folders(parent, judged)
            .map_err(|error| failed("create the folder of", text, &error)),
        _ => Ok(()),
    }
}

fn linked(action: &str, path: &str, lands: &Path) -> String {
    format!(
        "could not {action} {path}: it is a symbolic link to {}; write that path instead",
        lands.display()
    )
}

fn plain<'a>(path: &'a str, action: &str) -> Result<&'a Path, String> {
    let target = checked(path)?;
    match real::link(target) {
        Some(lands) => Err(linked(action, path, &lands)),
        None => Ok(target),
    }
}

fn refused(action: &str, path: &str, error: &std::io::Error) -> String {
    match real::link(Path::new(path)) {
        Some(lands) => linked(action, path, &lands),
        None => failed(action, path, error),
    }
}

impl ports::Files for Files {
    fn read(&self, path: &str) -> Result<String, String> {
        let target = checked(path)?;
        whole::text(target, issued::issued(target)).map_err(|error| failed("read", path, &error))
    }

    fn read_bytes(&self, path: &str) -> Result<Vec<u8>, String> {
        let target = checked(path)?;
        whole::bytes(target, issued::issued(target)).map_err(|error| failed("read", path, &error))
    }

    fn write(&self, path: &str, text: &str) -> Result<(), String> {
        let target = plain(path, "write")?;
        let judged = issued::issued(target);
        parents(target, judged, path)?;
        whole::put(target, judged, text.as_bytes()).map_err(|error| refused("write", path, &error))
    }

    fn write_private(&self, path: &str, text: &str) -> Result<(), String> {
        let target = checked(path)?;
        let judged = issued::issued(target);
        parents(target, judged, path)?;
        whole::replace(target, judged, text.as_bytes())
            .map_err(|error| failed("write", path, &error))
    }

    fn write_bytes(&self, path: &str, bytes: &[u8]) -> Result<(), String> {
        let target = plain(path, "write")?;
        let judged = issued::issued(target);
        parents(target, judged, path)?;
        whole::put(target, judged, bytes).map_err(|error| refused("write", path, &error))
    }

    fn append(&self, path: &str, text: &str) -> Result<(), String> {
        let target = plain(path, "append to")?;
        let judged = issued::issued(target);
        parents(target, judged, path)?;
        whole::extend(target, judged, text).map_err(|error| refused("append to", path, &error))
    }

    fn list(&self, folder: &str) -> Result<Vec<Entry>, String> {
        let base = checked(folder)?;
        listed::entries(base, issued::issued(base)).map_err(|error| failed("list", folder, &error))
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

    fn alone(&self, path: &str, wait_ms: u64, work: &mut dyn FnMut()) -> Result<bool, String> {
        let target = plain(path, "hold")?;
        let found = alone::held(target, wait_ms).map_err(|error| failed("hold", path, &error))?;
        let ran = found.is_some();
        if ran {
            work();
        }
        Ok(ran)
    }

    fn links(&self, path: &str) -> Result<u64, String> {
        let target = checked(path)?;
        let meta = fs::symlink_metadata(real::real(target))
            .map_err(|error| failed("count the names of", path, &error))?;
        if !meta.is_file() {
            return Err(format!(
                "{path} is not a regular file, so it has no names to count; name a file"
            ));
        }
        Ok(meta.nlink())
    }

    fn real(&self, path: &str) -> String {
        let Ok(target) = checked(path) else {
            return path.to_string();
        };
        let real = real::real(target);
        issued::issue(&real);
        real.to_string_lossy().into_owned()
    }
}

#[cfg(test)]
mod tests;
