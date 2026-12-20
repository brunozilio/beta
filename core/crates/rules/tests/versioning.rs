#[cfg(test)]
mod tests {
    use std::io::Write;
    use std::process::{Command, Output, Stdio};

    const SEPARATOR: char = '\u{1f}';

    fn run(current: &str, commits: &[&str], bump: Option<&str>) -> Output {
        let script = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../scripts/version.sh");
        let mut command = Command::new("sh");
        command
            .arg(script)
            .arg(current)
            .env_remove("BUMP")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        if let Some(level) = bump {
            command.env("BUMP", level);
        }
        let mut child = command.spawn().unwrap();
        let log: String = commits
            .iter()
            .map(|commit| format!("{SEPARATOR}{commit}\n"))
            .collect();
        child
            .stdin
            .take()
            .unwrap()
            .write_all(log.as_bytes())
            .unwrap();
        child.wait_with_output().unwrap()
    }

    fn next(current: &str, commits: &[&str]) -> String {
        next_with(current, commits, None)
    }

    fn next_with(current: &str, commits: &[&str], bump: Option<&str>) -> String {
        let output = run(current, commits, bump);
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8(output.stdout).unwrap().trim().to_string()
    }

    #[test]
    fn a_fix_bumps_the_patch() {
        assert_eq!(next("0.4.2", &["fix(ui): keep the cursor"]), "0.4.3");
    }

    #[test]
    fn any_other_type_bumps_the_patch_so_every_delivery_changes_the_version() {
        assert_eq!(
            next(
                "1.2.3",
                &["docs: explain the flow", "refactor(tools): split walk"]
            ),
            "1.2.4"
        );
    }

    #[test]
    fn a_feature_bumps_the_minor_and_resets_the_patch() {
        assert_eq!(
            next("1.2.3", &["fix: one", "feat(watch): poll Datadog"]),
            "1.3.0"
        );
    }

    #[test]
    fn a_breaking_change_bumps_the_major() {
        assert_eq!(next("1.2.3", &["feat(api)!: drop v1"]), "2.0.0");
        assert_eq!(
            next(
                "1.2.3",
                &["refactor: rename\n\nBREAKING CHANGE: the port moved"]
            ),
            "2.0.0"
        );
    }

    #[test]
    fn a_breaking_change_before_one_bumps_the_minor() {
        assert_eq!(next("0.4.2", &["fix!: change the reply"]), "0.5.0");
    }

    #[test]
    fn a_type_in_the_body_is_not_a_header() {
        assert_eq!(next("0.4.2", &["fix: one\n\nfeat: mentioned"]), "0.4.3");
    }

    #[test]
    fn bump_overrides_the_commits() {
        assert_eq!(next_with("0.9.4", &["fix: one"], Some("major")), "1.0.0");
    }

    #[test]
    fn refuses_a_version_that_is_not_semver() {
        assert!(!run("1.2", &["fix: one"], None).status.success());
        assert!(!run("01.2.3", &["fix: one"], None).status.success());
    }

    #[test]
    fn refuses_an_empty_log_instead_of_bumping_the_patch_for_nothing() {
        let refused = run("1.2.3", &[], None);
        assert!(!refused.status.success());
        assert!(refused.stdout.is_empty());
        assert!(String::from_utf8_lossy(&refused.stderr).contains("no commit"));
        assert!(!run("1.2.3", &[], Some("minor")).status.success());
    }

    #[test]
    fn refuses_an_unknown_bump() {
        assert!(!run("1.2.3", &["fix: one"], Some("huge")).status.success());
    }

    fn outside_any_repository(command: &mut Command) -> &mut Command {
        for (name, _) in std::env::vars().filter(|(name, _)| name.starts_with("GIT_")) {
            command.env_remove(name);
        }
        command
    }

    fn versioned(base: &str, head: &str) -> bool {
        let folder =
            std::env::temp_dir().join(format!("versioned-{}-{base}-{head}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        let git = |args: &[&str]| {
            let done = outside_any_repository(&mut Command::new("git"))
                .args(["-c", "user.name=t", "-c", "user.email=t@t.invalid"])
                .args(["-c", "core.hooksPath=/dev/null"])
                .args(args)
                .current_dir(&folder)
                .output()
                .unwrap();
            assert!(done.status.success(), "{done:?}");
        };
        let commit = |version: &str| {
            std::fs::write(
                folder.join("Cargo.toml"),
                format!("version = \"{version}\"\n"),
            )
            .unwrap();
            git(&["add", "Cargo.toml"]);
            git(&["commit", "-q", "--allow-empty", "-m", version]);
        };
        git(&["init", "-q"]);
        commit(base);
        git(&["tag", "base"]);
        commit(head);
        let script = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../scripts/versioned.sh");
        let ran = outside_any_repository(&mut Command::new("sh"))
            .arg(script)
            .arg("base")
            .current_dir(&folder)
            .output()
            .unwrap();
        let _ = std::fs::remove_dir_all(&folder);
        ran.status.success()
    }

    #[test]
    fn a_pull_request_must_raise_the_version_above_main() {
        assert!(versioned("0.114.0", "0.114.1"));
        assert!(versioned("0.9.9", "0.10.0"));
        assert!(!versioned("0.114.0", "0.114.0"));
        assert!(!versioned("0.114.0", "0.113.2"));
    }

    const GH: &str = r#"#!/bin/sh
echo "$*" >>"$STUB/log"
case "$1 $2 $*" in
  "pr list "*merged*) ;;
  "pr list "*) echo "https://github.invalid/pull/1" ;;
  "pr view "*mergeCommit*) cat "$STUB/merged" ;;
  "pr view "*mergeStateStatus*) echo BEHIND ;;
  "pr view "*)
    if [ -e "$STUB/asked" ] && [ -e "$STUB/merged" ]; then echo MERGED; else echo OPEN; fi
    : >"$STUB/asked"
    ;;
  "pr merge "*--auto*) [ ! -e "$STUB/refuses" ] ;;
  "pr checks "*) exit 1 ;;
esac
"#;

    struct Delivery {
        folder: std::path::PathBuf,
    }

    impl Delivery {
        fn git(&self, at: &str, args: &[&str]) -> String {
            let done = outside_any_repository(&mut Command::new("git"))
                .args(args)
                .current_dir(self.folder.join(at))
                .output()
                .unwrap();
            assert!(done.status.success(), "{args:?}: {done:?}");
            String::from_utf8(done.stdout).unwrap().trim().to_string()
        }

        fn commit(&self, at: &str, file: &str, text: &str, subject: &str) {
            std::fs::write(self.folder.join(at).join(file), text).unwrap();
            self.git(at, &["add", file]);
            self.git(at, &["commit", "-q", "-m", subject]);
        }

        fn open(name: &str) -> Self {
            let folder =
                std::env::temp_dir().join(format!("deliver-{}-{name}", std::process::id()));
            let _ = std::fs::remove_dir_all(&folder);
            std::fs::create_dir_all(folder.join("stub")).unwrap();
            let folder = folder.canonicalize().unwrap();
            std::fs::write(folder.join("stub/gh"), GH).unwrap();
            std::fs::write(folder.join("stub/cargo"), "#!/bin/sh\n: >Cargo.lock\n").unwrap();
            let it = Self { folder };
            it.git("", &["init", "-q", "--bare", "-b", "main", "origin.git"]);
            it.git("", &["init", "-q", "-b", "main", "main"]);
            for (key, value) in [
                ("user.name", "t"),
                ("user.email", "t@t.invalid"),
                ("core.hooksPath", "/dev/null"),
                ("commit.gpgsign", "false"),
                ("tag.gpgsign", "false"),
            ] {
                it.git("main", &["config", key, value]);
            }
            it.git("main", &["remote", "add", "origin", "../origin.git"]);
            it.commit(
                "main",
                "Cargo.toml",
                "version = \"0.1.0\"\n",
                "chore: start",
            );
            it.git("main", &["push", "-q", "-u", "origin", "main"]);
            it.git(
                "main",
                &["worktree", "add", "-q", "../tree", "-b", "change", "main"],
            );
            it.commit("tree", "fixed", "fixed\n", "fix: one");
            it.commit(
                "tree",
                "Cargo.toml",
                "version = \"0.1.1\"\n",
                "chore(release): v0.1.1",
            );
            it.git("tree", &["push", "-q", "-u", "origin", "change"]);
            it
        }

        fn merge_on_github(&self) -> String {
            self.git("main", &["merge", "-q", "--no-ff", "-m", "merge", "change"]);
            self.git("main", &["push", "-q", "origin", "main"]);
            let merged = self.git("main", &["rev-parse", "HEAD"]);
            self.git("main", &["reset", "-q", "--hard", "HEAD~1"]);
            std::fs::write(self.folder.join("stub/merged"), &merged).unwrap();
            merged
        }

        fn deliver(&self) -> Output {
            self.deliver_with(&[])
        }

        fn deliver_with(&self, settings: &[(&str, &str)]) -> Output {
            let script = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../scripts/deliver.sh");
            let stub = self.folder.join("stub");
            let path = format!(
                "{}:{}",
                stub.display(),
                std::env::var("PATH").unwrap_or_default()
            );
            let chmod = Command::new("chmod")
                .arg("+x")
                .arg(stub.join("gh"))
                .arg(stub.join("cargo"))
                .status();
            assert!(chmod.unwrap().success());
            let mut command = Command::new("sh");
            outside_any_repository(&mut command)
                .arg(script)
                .env("PATH", path)
                .env("STUB", &stub)
                .env("DELIVER_PAUSE", "0")
                .env_remove("DELIVER_MERGE")
                .env_remove("DELIVER_WAIT")
                .env_remove("BUMP")
                .current_dir(self.folder.join("tree"));
            for (key, value) in settings {
                command.env(key, value);
            }
            command.output().unwrap()
        }

        fn calls(&self) -> String {
            std::fs::read_to_string(self.folder.join("stub/log")).unwrap_or_default()
        }
    }

    impl Drop for Delivery {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.folder);
        }
    }

    #[test]
    fn a_pull_request_merged_while_delivery_waits_is_tagged_with_the_version_it_merged() {
        let delivery = Delivery::open("merged");
        let head = delivery.git("tree", &["rev-parse", "HEAD"]);
        let merged = delivery.merge_on_github();
        let done = delivery.deliver();
        assert!(done.status.success(), "{done:?}");
        assert_eq!(delivery.git("origin.git", &["tag", "-l"]), "v0.1.1");
        assert_eq!(
            delivery.git("origin.git", &["rev-parse", "v0.1.1^{commit}"]),
            merged
        );
        assert_eq!(
            delivery.git("origin.git", &["show", "v0.1.1:Cargo.toml"]),
            "version = \"0.1.1\""
        );
        assert_eq!(delivery.git("origin.git", &["rev-parse", "change"]), head);
    }

    #[test]
    fn delivery_run_again_after_tagging_finishes_the_cleanup() {
        let delivery = Delivery::open("tagged");
        let merged = delivery.merge_on_github();
        delivery.git("main", &["tag", "-a", "v0.1.1", "-m", "v0.1.1", &merged]);
        delivery.git("main", &["push", "-q", "origin", "v0.1.1"]);
        let done = delivery.deliver();
        assert!(done.status.success(), "{done:?}");
        assert_eq!(
            delivery.git("origin.git", &["rev-parse", "v0.1.1^{commit}"]),
            merged
        );
        assert!(!delivery.folder.join("tree").exists());
    }

    #[test]
    fn delivery_refuses_a_tag_that_points_at_another_commit() {
        let delivery = Delivery::open("mistagged");
        delivery.merge_on_github();
        delivery.git("main", &["tag", "-a", "v0.1.1", "-m", "v0.1.1", "HEAD"]);
        let done = delivery.deliver();
        assert!(!done.status.success());
        let said = String::from_utf8_lossy(&done.stderr);
        assert!(said.contains("already points at"), "{said}");
        assert!(delivery.folder.join("tree").exists());
    }

    fn moved_main(delivery: &Delivery, ours: &str, theirs: &str) -> Output {
        delivery.commit("tree", "Cargo.toml", ours, "feat: lint");
        delivery.commit("main", "Cargo.toml", theirs, "chore(release): v0.2.0");
        delivery.git("main", &["push", "-q", "origin", "main"]);
        delivery.deliver_with(&[("DELIVER_MERGE", "no")])
    }

    #[test]
    fn a_version_conflict_with_main_keeps_the_other_edits_of_the_branch() {
        let delivery = Delivery::open("conflict");
        let done = moved_main(
            &delivery,
            "version = \"0.1.1\"\n\n[lints]\nkept = 1\n",
            "version = \"0.2.0\"\n",
        );
        assert!(done.status.success(), "{done:?}");
        let pushed = delivery.git("origin.git", &["show", "change:Cargo.toml"]);
        assert_eq!(pushed, "version = \"0.3.0\"\n\n[lints]\nkept = 1");
    }

    #[test]
    fn a_conflict_beyond_the_version_line_stops_delivery() {
        let delivery = Delivery::open("beyond");
        let done = moved_main(
            &delivery,
            "version = \"0.1.1\"\nname = \"ours\"\n",
            "version = \"0.2.0\"\nname = \"theirs\"\n",
        );
        assert!(!done.status.success());
        let said = String::from_utf8_lossy(&done.stderr);
        assert!(said.contains("beyond the version line"), "{said}");
    }

    #[test]
    fn a_pull_request_that_cannot_merge_itself_is_never_merged_before_its_required_checks_pass() {
        let delivery = Delivery::open("unchecked");
        std::fs::write(delivery.folder.join("stub/refuses"), "").unwrap();
        let done = delivery.deliver();
        assert!(!done.status.success());
        assert!(String::from_utf8_lossy(&done.stderr).contains("required checks"));
        let calls = delivery.calls();
        assert!(calls.contains("pr checks https://github.invalid/pull/1 --required --watch"));
        assert_eq!(calls.matches("pr merge").count(), 1, "{calls}");
        assert_eq!(delivery.git("origin.git", &["tag", "-l"]), "");
    }

    fn pinned(used: &str) -> bool {
        let first_party = ["./", "actions/", "github/"];
        if first_party.iter().any(|owner| used.starts_with(owner)) {
            return true;
        }
        used.rsplit_once('@').is_some_and(|(_, commit)| {
            commit.len() == 40 && commit.chars().all(|c| c.is_ascii_hexdigit())
        })
    }

    #[test]
    fn an_action_from_outside_github_is_pinned_by_its_full_commit() {
        assert!(pinned("actions/checkout@v4") && pinned("./.github/actions/setup-rust"));
        assert!(!pinned("Swatinem/rust-cache@v2") && !pinned("someone/action@1a2b3c4"));
        let root = rules::root().join(".github");
        let loose: Vec<String> = rules::files::with_extension(&root, "yml")
            .iter()
            .flat_map(|path| {
                let text = rules::files::read(path);
                let used = text.lines().filter_map(|line| {
                    let line = line.trim().trim_start_matches("- ");
                    line.strip_prefix("uses:")
                        .map(|used| used.trim().to_string())
                });
                used.filter(|used| !pinned(used)).collect::<Vec<_>>()
            })
            .collect();
        assert!(
            loose.is_empty(),
            "pin each action from outside GitHub by its full commit, the tag it moves with can be moved: {loose:?}"
        );
    }
}
