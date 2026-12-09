use std::collections::hash_map::RandomState;
use std::fs;
use std::hash::{BuildHasher, Hasher};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

const GIT_TIMEOUT: Duration = Duration::from_secs(60);
const NO_COMMIT: &str = "Worktree isolation needs a git repository with at least one commit.";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Worktree {
    pub path: PathBuf,
    pub branch: String,
    root: PathBuf,
    base: String,
}

pub fn worktree_name(prefix: &str) -> String {
    format!(
        "{prefix}-{:06x}",
        RandomState::new().build_hasher().finish() & 0xff_ffff
    )
}

pub fn create(root: &Path, name: &str, cancel: &AtomicBool) -> Result<Worktree, String> {
    check_name(name)?;
    let path = root.join(".harness").join("worktrees").join(name);
    let branch = format!("worktree-{name}");
    let base = git(root, &["rev-parse", "HEAD"], cancel).map_err(|_| NO_COMMIT.to_string())?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("cannot create {}: {e}", parent.display()))?;
    }
    git(
        root,
        &["worktree", "add", "-b", &branch, utf8(&path)?, &base],
        cancel,
    )?;
    Ok(Worktree {
        path,
        branch,
        root: root.to_path_buf(),
        base,
    })
}

impl Worktree {
    pub fn finish(&self, cancel: &AtomicBool) -> Result<Option<String>, String> {
        let dirty = git(&self.path, &["status", "--porcelain"], cancel)?;
        let ahead = git(
            &self.path,
            &["rev-list", "--count", &format!("{}..HEAD", self.base)],
            cancel,
        )?;
        if !dirty.is_empty() || ahead != "0" {
            return Ok(Some(format!(
                "Worktree kept at {} on branch {}.",
                self.path.display(),
                self.branch
            )));
        }
        git(
            &self.root,
            &["worktree", "remove", "--force", utf8(&self.path)?],
            cancel,
        )?;
        git(&self.root, &["branch", "-D", &self.branch], cancel)?;
        Ok(None)
    }
}

pub fn branch(dir: &Path) -> Option<String> {
    let head = fs::read_to_string(git_dir(dir)?.join("HEAD")).ok()?;
    let head = head.trim();
    match head.strip_prefix("ref: refs/heads/") {
        Some(name) => Some(name.to_string()),
        None => head.get(..7).map(str::to_string),
    }
}

fn git_dir(dir: &Path) -> Option<PathBuf> {
    let dot = dir
        .ancestors()
        .map(|d| d.join(".git"))
        .find(|p| p.exists())?;
    if dot.is_dir() {
        return Some(dot);
    }
    let link = fs::read_to_string(&dot).ok()?;
    let target = PathBuf::from(link.trim().strip_prefix("gitdir: ")?);
    Some(dot.parent()?.join(target))
}

fn check_name(name: &str) -> Result<(), String> {
    let plain = !name.is_empty()
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    if plain {
        Ok(())
    } else {
        Err(format!(
            "Worktree name '{name}' may use letters, digits, - and _ only. Pick another name."
        ))
    }
}

fn utf8(path: &Path) -> Result<&str, String> {
    path.to_str()
        .ok_or_else(|| format!("{} is not valid UTF-8; rename it", path.display()))
}

fn git(cwd: &Path, args: &[&str], cancel: &AtomicBool) -> Result<String, String> {
    let mut command = Command::new("git");
    command.arg("-C").arg(cwd).args(args);
    let finished = crate::process::run(command, GIT_TIMEOUT, cancel)?;
    if finished.code != Some(0) {
        return Err(format!(
            "git {} failed: {}",
            args.join(" "),
            finished.output
        ));
    }
    Ok(finished.output)
}

#[cfg(test)]
mod tests {
    use super::{branch, create, worktree_name};
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::process::Command;
    use std::sync::atomic::AtomicBool;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_repo(tag: &str, commit: bool) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!("harness-wt-{tag}-{nanos}"));
        fs::create_dir_all(&root).unwrap();
        git_in(&root, &["init", "-q"]);
        if commit {
            git_in(
                &root,
                &[
                    "-c",
                    "user.name=t",
                    "-c",
                    "user.email=t@t",
                    "commit",
                    "-q",
                    "--allow-empty",
                    "-m",
                    "init",
                ],
            );
        }
        fs::canonicalize(&root).unwrap()
    }

    fn git_in(dir: &Path, args: &[&str]) -> String {
        let out = Command::new("git")
            .arg("-C")
            .arg(dir)
            .args(args)
            .output()
            .unwrap();
        assert!(out.status.success(), "git {args:?} failed");
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    }

    #[test]
    fn reads_the_branch_of_a_repo_and_of_a_worktree() {
        let root = temp_repo("branch", true);
        git_in(&root, &["checkout", "-q", "-b", "main-line"]);
        let nested = root.join("a").join("b");
        fs::create_dir_all(&nested).unwrap();
        assert_eq!(branch(&nested).as_deref(), Some("main-line"));
        let tree = create(&root, "side", &AtomicBool::new(false)).unwrap();
        assert_eq!(branch(&tree.path).as_deref(), Some("worktree-side"));
        git_in(&root, &["checkout", "-q", "--detach"]);
        assert_eq!(branch(&root).map(|b| b.len()), Some(7));
        fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn names_start_with_the_prefix_and_differ() {
        let first = worktree_name("session");
        assert!(first.starts_with("session-"));
        assert_ne!(first, worktree_name("session"));
    }

    #[test]
    fn creates_a_branch_and_removes_it_when_unchanged() {
        let root = temp_repo("clean", true);
        let cancel = AtomicBool::new(false);
        let tree = create(&root, "agent-1", &cancel).unwrap();
        assert_eq!(tree.branch, "worktree-agent-1");
        assert_eq!(tree.path, root.join(".harness/worktrees/agent-1"));
        assert!(tree.path.join(".git").exists());
        assert!(
            git_in(&root, &["branch", "--list", "worktree-agent-1"]).contains("worktree-agent-1")
        );

        assert_eq!(tree.finish(&cancel).unwrap(), None);
        assert!(!tree.path.exists());
        assert_eq!(git_in(&root, &["branch", "--list", "worktree-agent-1"]), "");
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn keeps_a_worktree_with_uncommitted_changes() {
        let root = temp_repo("dirty", true);
        let cancel = AtomicBool::new(false);
        let tree = create(&root, "dirty", &cancel).unwrap();
        fs::write(tree.path.join("notes.txt"), "work").unwrap();

        let kept = tree.finish(&cancel).unwrap().unwrap();
        assert_eq!(
            kept,
            format!(
                "Worktree kept at {} on branch worktree-dirty.",
                tree.path.display()
            )
        );
        assert!(tree.path.join("notes.txt").exists());
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn keeps_a_worktree_with_new_commits() {
        let root = temp_repo("ahead", true);
        let cancel = AtomicBool::new(false);
        let tree = create(&root, "ahead", &cancel).unwrap();
        git_in(
            &tree.path,
            &[
                "-c",
                "user.name=t",
                "-c",
                "user.email=t@t",
                "commit",
                "-q",
                "--allow-empty",
                "-m",
                "work",
            ],
        );

        assert!(tree.finish(&cancel).unwrap().is_some());
        assert!(tree.path.exists());
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn needs_a_commit_to_branch_from() {
        let root = temp_repo("empty", false);
        let cancel = AtomicBool::new(false);
        let err = create(&root, "x", &cancel).unwrap_err();
        assert_eq!(
            err,
            "Worktree isolation needs a git repository with at least one commit."
        );
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn refuses_names_that_leave_the_worktrees_folder() {
        let root = temp_repo("names", true);
        let cancel = AtomicBool::new(false);
        assert!(
            create(&root, "../escape", &cancel)
                .unwrap_err()
                .contains("may use letters")
        );
        assert!(create(&root, "", &cancel).is_err());
        fs::remove_dir_all(&root).unwrap();
    }
}
