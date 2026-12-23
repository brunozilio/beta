use super::built;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

struct Home(PathBuf);

impl Drop for Home {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn put(path: PathBuf, text: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

impl Home {
    fn new() -> Home {
        static COUNT: AtomicU64 = AtomicU64::new(0);
        let count = COUNT.fetch_add(1, Ordering::SeqCst);
        let named = format!("lighter-{}-{count}", std::process::id());
        let at = std::env::temp_dir().join(named);
        fs::create_dir_all(&at).unwrap();
        let home = Home(at.canonicalize().unwrap());
        let admin = home.0.join("shop/.git/worktrees/api");
        put(home.0.join("shop/.git/HEAD"), "ref: refs/heads/main");
        put(
            admin.join("gitdir"),
            &format!("{}/.git", home.tree().display()),
        );
        put(
            home.tree().join(".git"),
            &format!("gitdir: {}", admin.display()),
        );
        home
    }

    fn task(&self) -> PathBuf {
        self.0.join("board/tasks/task-a")
    }

    fn tree(&self) -> PathBuf {
        self.task().join("api")
    }

    fn given(&self, root: &Path, variables: &[(&str, &str)]) -> String {
        let each = |(name, value): &(&str, &str)| (name.to_string(), value.to_string());
        let variables: Vec<_> = variables.iter().map(each).collect();
        let all = built(&self.0, root, &variables);
        let all = all.iter().map(|(name, value)| format!("{name}={value}"));
        all.collect::<Vec<_>>().join(" ")
    }
}

const BOTH: &str = "CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=1";
const INCREMENTAL: &str = "CARGO_INCREMENTAL=0";
const DEBUG: &str = "CARGO_PROFILE_DEV_DEBUG=1";

#[test]
fn only_a_task_of_the_board_builds_lighter() {
    let home = Home::new();
    assert_eq!(home.given(&home.task(), &[]), BOTH);
    assert_eq!(home.given(&home.0.join("shop"), &[]), "");
    assert_eq!(home.given(&home.tree(), &[]), "");
}

#[test]
fn what_the_person_set_stays_theirs() {
    let home = Home::new();
    let task = home.task();
    assert_eq!(home.given(&task, &[("CARGO_INCREMENTAL", "1")]), DEBUG);
    assert_eq!(
        home.given(&task, &[("CARGO_PROFILE_DEV_DEBUG", "2")]),
        INCREMENTAL
    );
    put(
        home.0.join("me/.cargo/config.toml"),
        "[build]\nincremental = true\n",
    );
    let mine = home.0.join("me").to_string_lossy().into_owned();
    assert_eq!(home.given(&task, &[("HOME", &mine)]), DEBUG);
}

#[test]
fn what_the_repository_set_anywhere_in_it_stays_its_own() {
    for (file, text, left) in [
        ("Cargo.toml", "[profile.dev]\ndebug = 2\n", INCREMENTAL),
        ("Cargo.toml", "[profile.test]\nincremental = true\n", DEBUG),
        (
            "Cargo.toml",
            "[profile.dev.package.png]\nopt-level = 3\n",
            BOTH,
        ),
        (
            ".cargo/config.toml",
            "[env]\nCARGO_PROFILE_DEV_DEBUG = \"2\"\n",
            INCREMENTAL,
        ),
        (
            "server/rust/Cargo.toml",
            "[profile.dev]\ndebug = true\n",
            INCREMENTAL,
        ),
        ("Cargo.toml", "[profile.dev\ndebug = true\n", INCREMENTAL),
    ] {
        let home = Home::new();
        put(home.tree().join(file), text);
        assert_eq!(home.given(&home.task(), &[]), left, "{file} {text}");
    }
}
