use crate::curl;
use sdk::ports::{self, Archive, Download, Install, Item, Status, Step, Stored};
use std::collections::HashMap;
use std::fs;
use std::os::unix::fs::DirBuilderExt;
use std::path::{Component, Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Mutex, MutexGuard};

const MARK: &str = ".installed";
const PRIVATE: &str = ".private";
const UNFINISHED: &str = "the install did not finish; remove it and install again";
const OUTPUT_TAIL: usize = 400;

pub struct Installer {
    folder: PathBuf,
    live: Mutex<HashMap<String, Live>>,
}

#[derive(Clone)]
struct Live {
    state: &'static str,
    reason: Option<String>,
    received: u64,
    total: Option<u64>,
}

impl Installer {
    pub fn new(folder: PathBuf) -> Self {
        Installer {
            folder: std::path::absolute(&folder).unwrap_or(folder),
            live: Mutex::new(HashMap::new()),
        }
    }

    fn lock(&self) -> Result<MutexGuard<'_, HashMap<String, Live>>, String> {
        self.live
            .lock()
            .map_err(|_| "the installer broke; restart the program".to_string())
    }

    fn dir(&self, name: &str) -> PathBuf {
        self.folder.join(name)
    }

    fn set(&self, name: &str, change: impl FnOnce(&mut Live)) {
        if let Ok(mut live) = self.lock()
            && let Some(each) = live.get_mut(name)
        {
            change(each);
        }
    }
}

fn valid_name(name: &str) -> Result<(), String> {
    let plain = name
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || "._-".contains(c));
    if name.is_empty() || name.len() > 200 || !plain || name.starts_with('.') || name.contains("..")
    {
        return Err(format!(
            "`{name}` is not a valid install name; use letters, digits, `.`, `_` and `-` only"
        ));
    }
    Ok(())
}

fn relative(path: &str) -> Result<PathBuf, String> {
    let given = Path::new(path);
    let clean = !path.is_empty()
        && !path.contains('\0')
        && given
            .components()
            .all(|part| matches!(part, Component::Normal(_)));
    if clean {
        Ok(given.to_path_buf())
    } else {
        Err(format!(
            "`{path}` must be a relative path inside the install folder, without `..`"
        ))
    }
}

fn failed(action: &str, error: &std::io::Error) -> String {
    format!("could not {action}: {error}; check the data folder and its free space")
}

fn private_folder(path: &Path) -> Result<(), String> {
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(path)
        .map_err(|error| failed("create a folder", &error))
}

fn hash_of(file: &Path) -> Result<String, String> {
    let (dir, name) = (
        file.parent().unwrap_or(Path::new(".")),
        file.file_name().unwrap_or_default(),
    );
    let local = Path::new("./").join(name);
    for (program, args) in [("sha256sum", &[][..]), ("shasum", &["-a", "256"][..])] {
        let output = Command::new(program)
            .args(args)
            .arg(&local)
            .current_dir(dir)
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .output();
        if let Ok(done) = output
            && done.status.success()
        {
            let text = String::from_utf8_lossy(&done.stdout).into_owned();
            return Ok(text.split_whitespace().next().unwrap_or("").to_lowercase());
        }
    }
    Err("could not check the download: sha256sum or shasum is not installed".to_string())
}

fn verify(file: &Path, wanted: &str) -> Result<(), String> {
    if wanted.is_empty() {
        return Ok(());
    }
    if wanted.len() != 64 || !wanted.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err("the expected sha256 is not 64 hex digits; fix the install".to_string());
    }
    if hash_of(file)? == wanted.to_lowercase() {
        return Ok(());
    }
    let _ = fs::remove_file(file);
    Err(
        "the download does not match its sha256 and was deleted; try again or check the source"
            .to_string(),
    )
}

fn leaf_of(url: &str) -> String {
    let path = url.split(['?', '#']).next().unwrap_or("");
    let last = path.rsplit('/').next().unwrap_or("");
    if last.is_empty() {
        "download".to_string()
    } else {
        last.to_string()
    }
}

fn unzip(archive: &Path, into: &Path) -> Result<(), String> {
    private_folder(into)?;
    let done = Command::new("unzip")
        .args(["-o", "-q"])
        .arg(archive)
        .arg("-d")
        .arg(into)
        .stdin(Stdio::null())
        .output()
        .map_err(|error| format!("could not run unzip: {error}; install unzip and try again"))?;
    if done.status.success() {
        return Ok(());
    }
    Err(format!("unzip failed: {}", tail(&done.stderr)))
}

fn tail(bytes: &[u8]) -> String {
    let text = String::from_utf8_lossy(bytes);
    let text = text.trim();
    let skip = text.chars().count().saturating_sub(OUTPUT_TAIL);
    text.chars().skip(skip).collect()
}

fn size_of(path: &Path) -> u64 {
    fs::metadata(path).map_or(0, |meta| meta.len())
}

fn files_in(root: &Path, at: &Path, top: bool) -> Vec<Stored> {
    let mut found = Vec::new();
    for entry in fs::read_dir(at).into_iter().flatten().flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        if top && name.starts_with('.') {
            continue;
        }
        if kind.is_dir() {
            found.extend(files_in(root, &entry.path(), false));
        } else if kind.is_file()
            && let Ok(path) = entry.path().strip_prefix(root)
        {
            found.push(Stored {
                path: path.to_string_lossy().into_owned(),
                bytes: size_of(&entry.path()),
            });
        }
    }
    found.sort_by(|a, b| a.path.cmp(&b.path));
    found
}

impl Installer {
    fn download(
        &self,
        name: &str,
        dir: &Path,
        index: usize,
        step: &Download,
    ) -> Result<(), String> {
        let to = step.to.as_deref().map(relative).transpose()?;
        let part = dir.join(format!(".part-{index}"));
        curl::download(&step.url, &step.headers, &part.to_string_lossy())?;
        let bytes = size_of(&part);
        let placed = verify(&part, &step.sha256).and_then(|()| match step.archive {
            Archive::Zip => unzip(
                &part,
                &to.map_or(dir.to_path_buf(), |inside| dir.join(inside)),
            ),
            Archive::None => {
                let leaf = to.unwrap_or_else(|| PathBuf::from(leaf_of(&step.url)));
                place(&part, &dir.join(relative(&leaf.to_string_lossy())?))
            }
        });
        let _ = fs::remove_file(&part);
        placed?;
        self.set(name, |live| live.received += bytes);
        Ok(())
    }

    fn command(&self, dir: &Path, command: &str, args: &[String]) -> Result<(), String> {
        let shown = dir.to_string_lossy();
        if command.is_empty() || command.contains('\0') {
            return Err("an install step has no command; fix the install".to_string());
        }
        let done = Command::new(command.replace("{dir}", &shown))
            .args(args.iter().map(|arg| arg.replace("{dir}", &shown)))
            .current_dir(dir)
            .stdin(Stdio::null())
            .output()
            .map_err(|error| {
                format!("could not run {command}: {error}; install it and try again")
            })?;
        if done.status.success() {
            return Ok(());
        }
        let text = [done.stderr, done.stdout].concat();
        Err(format!(
            "{command} failed ({}): {}",
            done.status,
            tail(&text)
        ))
    }

    fn steps(&self, install: &Install, dir: &Path) -> Result<(), String> {
        for (index, step) in install.steps.iter().enumerate() {
            match step {
                Step::Download(download) => self.download(&install.name, dir, index, download)?,
                Step::Run { command, args } => self.command(dir, command, args)?,
            }
        }
        fs::write(dir.join(MARK), "").map_err(|error| failed("mark the install as done", &error))
    }

    fn state_of(&self, name: &str) -> Option<Live> {
        if let Some(each) = self.lock().ok()?.get(name).cloned() {
            return Some(each);
        }
        let dir = self.dir(name);
        let done = |state, reason: Option<&str>, received| Live {
            state,
            reason: reason.map(str::to_string),
            received,
            total: None,
        };
        if dir.join(MARK).is_file() {
            let bytes = files_in(&dir, &dir, true)
                .iter()
                .map(|file| file.bytes)
                .sum();
            return Some(done("installed", None, bytes));
        }
        dir.is_dir().then(|| done("failed", Some(UNFINISHED), 0))
    }

    fn item(&self, name: &str) -> Option<Item> {
        let live = self.state_of(name)?;
        let dir = self.dir(name);
        Some(Item {
            name: name.to_string(),
            files: files_in(&dir, &dir, true),
            state: live.state.to_string(),
            reason: live.reason,
            received: live.received,
            total: live.total,
        })
    }

    fn status_of(&self, name: &str, program: &str) -> Status {
        let live = self.state_of(name);
        Status {
            state: live
                .as_ref()
                .map_or("absent", |each| each.state)
                .to_string(),
            program: self.dir(name).join(program).to_string_lossy().into_owned(),
            received: live.as_ref().map_or(0, |each| each.received),
            total: live.and_then(|each| each.total),
        }
    }
}

fn place(part: &Path, target: &Path) -> Result<(), String> {
    if let Some(parent) = target.parent() {
        private_folder(parent)?;
    }
    fs::rename(part, target).map_err(|error| failed("store the download", &error))
}

impl ports::Installer for Installer {
    fn folder(&self) -> String {
        self.folder.to_string_lossy().into_owned()
    }

    fn private(&self, name: &str) -> Result<String, String> {
        valid_name(name)?;
        let path = self.folder.join(PRIVATE).join(name);
        private_folder(&path)?;
        Ok(path.to_string_lossy().into_owned())
    }

    fn list(&self) -> Result<Vec<Item>, String> {
        let Ok(read) = fs::read_dir(&self.folder) else {
            return Ok(Vec::new());
        };
        let mut items: Vec<Item> = read
            .flatten()
            .filter(|entry| entry.path().is_dir())
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .filter(|name| valid_name(name).is_ok())
            .filter_map(|name| self.item(&name))
            .collect();
        items.sort_by(|a, b| a.name.cmp(&b.name));
        Ok(items)
    }

    fn remove(&self, name: &str) -> Result<(), String> {
        valid_name(name)?;
        if self
            .lock()?
            .get(name)
            .is_some_and(|live| live.state == "installing")
        {
            return Err(format!("{name} is still installing; wait for it to finish"));
        }
        for path in [self.dir(name), self.folder.join(PRIVATE).join(name)] {
            if path.exists() {
                fs::remove_dir_all(&path)
                    .map_err(|error| failed(&format!("remove {name}"), &error))?;
            }
        }
        self.lock()?.remove(name);
        Ok(())
    }

    fn status(&self, name: &str, program: &str) -> Result<Status, String> {
        valid_name(name)?;
        relative(program)?;
        Ok(self.status_of(name, program))
    }

    fn run(&self, install: &Install) -> Result<Status, String> {
        valid_name(&install.name)?;
        relative(&install.program)?;
        let total: u64 = install
            .steps
            .iter()
            .filter_map(|step| match step {
                Step::Download(download) => download.bytes,
                Step::Run { .. } => None,
            })
            .sum();
        self.start(install, (total > 0).then_some(total))?;
        let result = self.steps(install, &self.dir(&install.name));
        match result {
            Ok(()) => {
                self.lock()?.remove(&install.name);
            }
            Err(reason) => {
                self.set(&install.name, |live| {
                    live.state = "failed";
                    live.reason = Some(reason.clone());
                });
                return Err(format!("installing {} failed: {reason}", install.name));
            }
        }
        Ok(self.status_of(&install.name, &install.program))
    }
}

impl Installer {
    fn start(&self, install: &Install, total: Option<u64>) -> Result<(), String> {
        let dir = self.dir(&install.name);
        {
            let mut live = self.lock()?;
            if live
                .get(&install.name)
                .is_some_and(|each| each.state == "installing")
            {
                return Err(format!(
                    "{} is already installing; wait for it",
                    install.name
                ));
            }
            live.insert(
                install.name.clone(),
                Live {
                    state: "installing",
                    reason: None,
                    received: 0,
                    total,
                },
            );
        }
        let prepared = (|| {
            if dir.exists() {
                fs::remove_dir_all(&dir)
                    .map_err(|error| failed("clear the old install", &error))?;
            }
            private_folder(&dir)
        })();
        if prepared.is_err() {
            self.lock()?.remove(&install.name);
        }
        prepared
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{Folder, Server};
    use ports::Installer as _;

    const HELLO: &str = "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824";

    fn download(url: String, sha256: &str, to: Option<&str>, archive: Archive) -> Step {
        Step::Download(Download {
            url,
            sha256: sha256.to_string(),
            archive,
            to: to.map(str::to_string),
            headers: vec![("authorization".to_string(), "Bearer TOKEN".to_string())],
            bytes: Some(5),
        })
    }

    fn install(name: &str, steps: Vec<Step>) -> Install {
        Install {
            name: name.to_string(),
            program: "model.bin".to_string(),
            steps,
            wait_ms: 0,
        }
    }

    fn setup(name: &str) -> (Folder, Installer) {
        let folder = Folder::new(name);
        let installer = Installer::new(PathBuf::from(folder.join("data")));
        (folder, installer)
    }

    #[test]
    fn a_download_with_the_right_sha256_is_stored_listed_and_reported_installed() {
        let (_folder, installer) = setup("install-ok");
        let server = Server::start(vec![Server::reply(200, "hello")]);
        let steps = vec![download(
            server.url("/m"),
            HELLO,
            Some("sub/model.bin"),
            Archive::None,
        )];
        let status = installer.run(&install("owner--repo", steps)).unwrap();
        assert_eq!((status.state.as_str(), status.received), ("installed", 5));
        assert!(status.program.ends_with("/owner--repo/model.bin"));
        let items = installer.list().unwrap();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].state, "installed");
        assert_eq!(
            items[0].files,
            vec![Stored {
                path: "sub/model.bin".to_string(),
                bytes: 5
            }]
        );
        let stored =
            fs::read_to_string(installer.dir("owner--repo").join("sub/model.bin")).unwrap();
        assert_eq!(stored, "hello");
        assert!(
            server.requests()[0]
                .to_lowercase()
                .contains("authorization: bearer token")
        );
    }

    #[test]
    fn a_wrong_sha256_fails_the_install_keeps_no_file_and_says_why() {
        let (_folder, installer) = setup("install-bad-sha");
        let server = Server::start(vec![Server::reply(200, "hello")]);
        let wrong = "0".repeat(64);
        let steps = vec![download(
            server.url("/m"),
            &wrong,
            Some("model.bin"),
            Archive::None,
        )];
        let error = installer.run(&install("m", steps)).unwrap_err();
        assert!(error.contains("does not match its sha256"));
        assert!(!error.contains("TOKEN"));
        let item = installer.list().unwrap().remove(0);
        assert_eq!(item.state, "failed");
        assert!(item.reason.unwrap().contains("sha256"));
        assert!(item.files.is_empty());
        assert_eq!(installer.status("m", "model.bin").unwrap().state, "failed");
    }

    #[test]
    fn a_refused_download_fails_with_the_http_reason_and_a_retry_starts_clean() {
        let (_folder, installer) = setup("install-refused");
        let server = Server::start(vec![Server::reply(404, "no"), Server::reply(200, "hello")]);
        let steps = |url: String| vec![download(url, HELLO, Some("model.bin"), Archive::None)];
        let error = installer
            .run(&install("m", steps(server.url("/m"))))
            .unwrap_err();
        assert!(error.contains("refused the download"));
        let status = installer
            .run(&install("m", steps(server.url("/m"))))
            .unwrap();
        assert_eq!(status.state, "installed");
    }

    #[test]
    fn a_zip_is_unzipped_into_the_install_folder() {
        let (folder, installer) = setup("install-zip");
        let source = folder.join("src");
        fs::create_dir_all(&source).unwrap();
        fs::write(format!("{source}/tool"), "binary").unwrap();
        let archive = folder.join("pack.zip");
        let made = Command::new("zip")
            .args(["-q", "-j", &archive, &format!("{source}/tool")])
            .status();
        if !made.is_ok_and(|status| status.success()) {
            return;
        }
        let bytes = fs::read(&archive).unwrap();
        let server = Server::start(vec![Server::file(&bytes)]);
        let steps = vec![download(server.url("/p.zip"), "", None, Archive::Zip)];
        let status = installer.run(&install("pack", steps)).unwrap();
        assert_eq!(status.state, "installed");
        let items = installer.list().unwrap();
        assert!(items[0].files.iter().any(|file| file.path == "tool"));
        assert!(
            items[0]
                .files
                .iter()
                .all(|file| !file.path.contains("part"))
        );
    }

    #[test]
    fn run_steps_get_the_install_folder_and_a_failing_one_fails_the_install() {
        let (_folder, installer) = setup("install-run");
        let good = Step::Run {
            command: "sh".to_string(),
            args: ["-c", "echo made > \"$0/made.txt\"", "{dir}"]
                .map(String::from)
                .to_vec(),
        };
        let status = installer.run(&install("tool", vec![good])).unwrap();
        assert_eq!(status.state, "installed");
        assert_eq!(installer.list().unwrap()[0].files[0].path, "made.txt");
        let bad = Step::Run {
            command: "sh".to_string(),
            args: ["-c", "echo nope >&2; exit 4"].map(String::from).to_vec(),
        };
        let error = installer.run(&install("broken", vec![bad])).unwrap_err();
        assert!(error.contains("nope"));
        let missing = Step::Run {
            command: "no-such-program-here".to_string(),
            args: Vec::new(),
        };
        assert!(installer.run(&install("gone", vec![missing])).is_err());
    }

    #[test]
    fn remove_deletes_the_install_and_its_private_folder_and_state_survives_a_restart() {
        let (folder, installer) = setup("install-remove");
        let step = Step::Run {
            command: "true".to_string(),
            args: Vec::new(),
        };
        installer.run(&install("keep", vec![step])).unwrap();
        let private = installer.private("keep").unwrap();
        assert!(Path::new(&private).is_dir());
        let again = Installer::new(PathBuf::from(folder.join("data")));
        assert_eq!(again.list().unwrap()[0].state, "installed");
        again.remove("keep").unwrap();
        assert!(again.list().unwrap().is_empty());
        assert!(!Path::new(&private).exists());
        assert_eq!(again.status("keep", "model.bin").unwrap().state, "absent");
        again.remove("keep").unwrap();
    }

    #[test]
    fn names_and_paths_that_escape_the_folder_are_refused() {
        let (_folder, installer) = setup("install-escape");
        for name in ["../x", "a/b", ".hidden", "", "a..b"] {
            assert!(installer.remove(name).is_err(), "{name}");
            assert!(installer.private(name).is_err(), "{name}");
            assert!(installer.status(name, "p").is_err(), "{name}");
        }
        assert!(installer.status("ok", "../p").is_err());
        let server = Server::start(Vec::new());
        for to in ["../out", "/etc/out", "a/../../b"] {
            let steps = vec![download(server.url("/m"), "", Some(to), Archive::None)];
            assert!(installer.run(&install("ok", steps)).is_err(), "{to}");
        }
        let mut bad = install("ok", Vec::new());
        bad.program = "/abs".to_string();
        assert!(installer.run(&bad).is_err());
    }
}
