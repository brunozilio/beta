use super::super::testing::apart;
use super::*;

fn git(at: &Path, words: &[&str]) {
    let who = ["-c", "user.name=a", "-c", "user.email=a@a.invalid"];
    let ran = apart("git").args(who).args(words).current_dir(at).output();
    let ran = ran.unwrap();
    assert!(
        ran.status.success(),
        "{}",
        String::from_utf8_lossy(&ran.stderr)
    );
}

fn written(at: &Path, files: &[(&str, &str)]) {
    for (name, text) in files {
        let file = at.join(name);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, text).unwrap();
    }
}

struct Bench(PathBuf);

impl Bench {
    fn new(name: &str) -> Bench {
        let at = std::env::temp_dir().join(format!("patched-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&at);
        fs::create_dir_all(at.join("shop")).unwrap();
        let bench = Bench(at.canonicalize().unwrap());
        let tree = bench.0.join("shop");
        git(&tree, &["init", "-q"]);
        let begun = [
            ("app", "one\n"),
            (".gitignore", "out\nkept\n"),
            ("kept", "k\n"),
        ];
        written(&tree, &begun);
        git(&tree, &["add", "-A", "-f"]);
        git(&tree, &["commit", "-qm", "a"]);
        written(&tree, &[("own", "own\n")]);
        bench
    }

    fn places(&self) -> (PathBuf, PathBuf, Kept) {
        let own = Kept::at(self.0.join("board/copies/shop"));
        (self.0.join("shop"), self.0.join("copy/shop"), own)
    }

    fn told(&self) -> Result<String, String> {
        let (_, copy, own) = self.places();
        let patch = own.patch(&copy, "prototype_1")?;
        Ok(String::from_utf8(patch).unwrap())
    }

    fn applies(&self, patch: &str) -> bool {
        fs::write(self.0.join("p.diff"), patch).unwrap();
        let mut git = apart("git");
        git.args(["apply", "../p.diff"])
            .current_dir(self.0.join("shop"));
        git.output().unwrap().status.success()
    }
}

impl Drop for Bench {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn the_patch_holds_the_screen_without_the_mocks_and_applies_to_the_project() {
    let bench = Bench::new("whole");
    let (tree, copy, own) = bench.places();
    assert!(!own.stands(&copy) && bench.told().is_err());
    own.begins(&tree, &copy).unwrap();
    assert!(own.stands(&copy));
    assert!(bench.told().unwrap_err().contains("same as the project"));
    let made = [
        ("app", "one\ntwo\n"),
        ("out/built", "x"),
        ("new", "new\n"),
        ("src/prototype_1/api.js", "m"),
        ("lib/.git/config", "[core]\n"),
    ];
    written(&copy, &made);
    std::os::unix::fs::symlink("/etc/hosts", copy.join("leaves")).unwrap();
    let told = bench.told().unwrap();
    assert!(told.contains("+two") && told.contains("b/new"), "{told}");
    for left in [
        "prototype_1",
        "built",
        "b/own",
        "b/kept",
        "lib/",
        "localhost",
    ] {
        assert!(!told.contains(left), "{left}: {told}");
    }
    assert!(bench.applies(&told));
    assert_eq!(fs::read_to_string(tree.join("app")).unwrap(), "one\ntwo\n");
    written(&copy, &[("app", &"line\n".repeat(300_000))]);
    assert!(bench.told().unwrap_err().contains("1 MB"));
}

#[test]
fn what_changed_in_the_project_since_the_copy_is_never_taken_back() {
    let bench = Bench::new("since");
    let (tree, copy, own) = bench.places();
    own.begins(&tree, &copy).unwrap();
    written(&copy, &[("new", "new\n")]);
    written(&tree, &[("app", "one\nbuilt\n"), ("later", "later\n")]);
    let told = bench.told().unwrap();
    assert!(!told.contains("built") && !told.contains("later"), "{told}");
    assert!(bench.applies(&told));
    assert_eq!(
        fs::read_to_string(tree.join("app")).unwrap(),
        "one\nbuilt\n"
    );
    fs::remove_file(tree.join("new")).unwrap();
    written(&copy, &[("app", "other\n")]);
    let told = bench.told().unwrap();
    assert!(!bench.applies(&told));
    assert_eq!(
        fs::read_to_string(tree.join("app")).unwrap(),
        "one\nbuilt\n"
    );
}

#[test]
fn a_folder_that_no_copy_made_is_known() {
    let bench = Bench::new("foreign");
    let (tree, copy, own) = bench.places();
    assert!(!own.foreign(&copy));
    written(&copy, &[("mine", "mine")]);
    assert!(own.foreign(&copy));
    own.begins(&tree, &copy).unwrap();
    assert!(!own.foreign(&copy));
}
