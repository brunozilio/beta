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
mod tests {
    use super::*;
    use crate::testing::Folder;
    use ports::Files as _;

    #[test]
    fn a_private_file_is_left_readable_by_its_owner_alone_even_when_it_was_open_before() {
        let folder = Folder::new("files-private");
        let path = folder.join("grants.json");
        Files.write(&path, "{}").unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o644)).unwrap();
        Files.write_private(&path, "{\"a\":1}").unwrap();
        let mode = fs::metadata(&path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600);
        assert_eq!(Files.read(&path).unwrap(), "{\"a\":1}");
    }

    #[test]
    fn a_written_file_reads_back_and_creates_its_parent_folders() {
        let folder = Folder::new("files-round");
        let path = folder.join("a/b/c.txt");
        Files.write(&path, "hello").unwrap();
        assert_eq!(Files.read(&path).unwrap(), "hello");
        assert!(Files.exists(&path));
    }

    #[test]
    fn the_real_path_follows_links_even_for_a_file_that_does_not_exist_yet() {
        let folder = Folder::new("files-real");
        let outside = Folder::new("files-real-outside");
        Files.write(&folder.join("inside/a.txt"), "x").unwrap();
        std::os::unix::fs::symlink(outside.text(), folder.join("link")).unwrap();
        let root = Files.real(&folder.text());
        assert_eq!(
            Files.real(&folder.join("inside/a.txt")),
            format!("{root}/inside/a.txt")
        );
        assert_eq!(
            Files.real(&folder.join("inside/new/b.txt")),
            format!("{root}/inside/new/b.txt")
        );
        let escaped = Files.real(&folder.join("link/secret.txt"));
        assert_eq!(
            escaped,
            format!("{}/secret.txt", Files.real(&outside.text()))
        );
        assert!(!escaped.starts_with(&root));
    }

    #[test]
    fn append_adds_to_the_end_and_creates_the_file() {
        let folder = Folder::new("files-append");
        let path = folder.join("log/x.txt");
        Files.append(&path, "one ").unwrap();
        Files.append(&path, "two").unwrap();
        assert_eq!(Files.read(&path).unwrap(), "one two");
    }

    #[test]
    fn bytes_that_are_not_text_are_written_as_they_are() {
        let folder = Folder::new("files-bytes");
        let path = folder.join("deep/archive.tar.gz");
        Files.write_bytes(&path, &[0x1f, 0x8b, 0xff, 0x00]).unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), vec![0x1f, 0x8b, 0xff, 0x00]);
    }

    #[test]
    fn list_shows_one_level_sorted_with_the_folder_flag() {
        let folder = Folder::new("files-list");
        Files.write(&folder.join("b.txt"), "").unwrap();
        Files.write(&folder.join("a/deep.txt"), "").unwrap();
        let entries = Files.list(&folder.text()).unwrap();
        let seen: Vec<(bool, &str)> = entries
            .iter()
            .map(|entry| (entry.folder, entry.path.rsplit('/').next().unwrap_or("")))
            .collect();
        assert_eq!(seen, vec![(true, "a"), (false, "b.txt")]);
    }

    #[test]
    fn remove_deletes_a_file_and_an_empty_folder_but_not_a_full_one() {
        let folder = Folder::new("files-remove");
        let file = folder.join("d/f.txt");
        Files.write(&file, "x").unwrap();
        assert!(Files.remove(&folder.join("d")).is_err());
        Files.remove(&file).unwrap();
        Files.remove(&folder.join("d")).unwrap();
        assert!(!Files.exists(&folder.join("d")));
    }

    #[test]
    fn errors_say_what_to_do_and_bad_paths_are_refused() {
        let folder = Folder::new("files-errors");
        let error = Files.read(&folder.join("missing")).unwrap_err();
        assert!(error.contains("check the path"));
        assert!(Files.read("").is_err());
        assert!(Files.write("a\0b", "x").is_err());
        assert!(!Files.exists(""));
    }
}
