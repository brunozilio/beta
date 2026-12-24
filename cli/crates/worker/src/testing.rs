use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

pub struct Folder(pub PathBuf);

impl Folder {
    pub fn new(name: &str) -> Folder {
        let at = std::env::temp_dir().join(format!("worker-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&at);
        fs::create_dir_all(&at).unwrap();
        Folder(at.canonicalize().unwrap())
    }

    pub fn write(&self, name: &str, text: &str) -> PathBuf {
        let file = self.0.join(name);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(&file, text).unwrap();
        file
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

pub fn git(folder: &Path, words: &[&str]) {
    let who = ["-c", "user.name=t", "-c", "user.email=t@t"];
    let mut command = Command::new("git");
    let kept = std::env::vars().filter(|(name, _)| name.starts_with("GIT_"));
    for (name, _) in kept {
        command.env_remove(name);
    }
    let ran = command
        .args(who)
        .args(words)
        .current_dir(folder)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .output()
        .unwrap();
    assert!(
        ran.status.success(),
        "{}",
        String::from_utf8_lossy(&ran.stderr)
    );
}

pub fn task(folder: &Folder) -> PathBuf {
    let repo = folder.0.join("repo");
    fs::create_dir_all(&repo).unwrap();
    git(&repo, &["init", "-q", "-b", "main"]);
    folder.write("repo/.gitignore", "target/\n");
    folder.write("repo/a.txt", "one\n");
    git(&repo, &["add", "."]);
    git(&repo, &["commit", "-qm", "start"]);
    let root = folder.0.join("task");
    fs::create_dir_all(&root).unwrap();
    let tree = root.join("repo");
    git(
        &repo,
        &[
            "worktree",
            "add",
            "-q",
            "-b",
            "task",
            &tree.to_string_lossy(),
        ],
    );
    root
}
