#[cfg(test)]
mod tests {
    use std::io::{Error, ErrorKind, Write};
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
        let given = child.stdin.take().unwrap().write_all(log.as_bytes());
        let unread = |error: &Error| error.kind() == ErrorKind::BrokenPipe;
        assert!(given.as_ref().err().is_none_or(unread), "{given:?}");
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
    fn a_refusal_is_told_even_when_the_script_leaves_the_commits_unread() {
        let long = format!("fix: {}", "x".repeat(1 << 20));
        let output = run("1.2", &[&long], None);
        assert!(!output.status.success());
        assert!(String::from_utf8_lossy(&output.stderr).contains("usage: version.sh"));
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

    const GH: &str = r#"#!/bin/sh
echo "$*" >>"$STUB/log"
case "$1 $2 $*" in
  "pr list "*merged*) ;;
  "pr list "*) if [ ! -e "$STUB/unopened" ]; then echo "https://github.invalid/pull/1"; fi ;;
  "pr create "*) echo "https://github.invalid/pull/1" ;;
  "pr view "*mergeCommit*) cat "$STUB/merged" ;;
  "pr view "*)
    if [ -e "$STUB/asked" ] && [ -e "$STUB/merged" ]; then echo MERGED; else echo OPEN; fi
    : >"$STUB/asked"
    ;;
  "pr merge "*) if [ -e "$STUB/refuses" ]; then echo "not mergeable" >&2; exit 1; fi ;;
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
            self.delivery(settings).output().unwrap()
        }

        fn delivery(&self, settings: &[(&str, &str)]) -> Command {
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
            command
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
    fn delivery_merges_the_pull_request_itself_and_only_at_the_commit_it_pushed() {
        let delivery = Delivery::open("itself");
        let head = delivery.git("tree", &["rev-parse", "HEAD"]);
        delivery.deliver_with(&[("DELIVER_WAIT", "0")]);
        let asked =
            format!("pr merge https://github.invalid/pull/1 --merge --match-head-commit {head}");
        assert!(delivery.calls().contains(&asked), "{}", delivery.calls());
        assert!(!delivery.calls().contains("--auto"));
    }

    #[test]
    fn a_pull_request_github_refuses_to_merge_is_never_tagged_and_says_why() {
        let delivery = Delivery::open("refused");
        std::fs::write(delivery.folder.join("stub/refuses"), "").unwrap();
        let done = delivery.deliver_with(&[("DELIVER_WAIT", "0")]);
        assert!(!done.status.success());
        let said = String::from_utf8_lossy(&done.stderr);
        assert!(
            said.contains("still open") && said.contains("not mergeable"),
            "{said}"
        );
        assert_eq!(delivery.git("origin.git", &["tag", "-l"]), "");
    }

    fn unopened(name: &str) -> Delivery {
        let delivery = Delivery::open(name);
        delivery.git("tree", &["reset", "-q", "--hard", "HEAD~1"]);
        delivery.git("tree", &["push", "-q", "origin", "--delete", "change"]);
        std::fs::write(delivery.folder.join("stub/unopened"), "").unwrap();
        delivery
    }

    #[test]
    fn a_first_delivery_behind_main_takes_main_in_and_versions_above_it() {
        let delivery = unopened("behind");
        delivery.commit(
            "main",
            "Cargo.toml",
            "version = \"0.2.0\"\n",
            "chore(release): v0.2.0",
        );
        delivery.git("main", &["push", "-q", "origin", "main"]);
        let done = delivery.deliver_with(&[("DELIVER_MERGE", "no")]);
        assert!(done.status.success(), "{done:?}");
        let kept = delivery.git("tree", &["show", "HEAD:Cargo.toml"]);
        assert_eq!(kept, "version = \"0.2.1\"");
        assert!(
            delivery
                .calls()
                .contains("--title fix: one --body - fix: one")
        );
    }

    #[test]
    fn a_commit_made_after_the_change_was_read_is_never_delivered_unread() {
        let delivery = unopened("late");
        let folder = delivery.folder.to_string_lossy();
        let reader =
            format!("cat >/dev/null; git -C {folder}/tree commit -q --allow-empty -m late; false");
        let reader = format!("sh -c '{reader}'");
        delivery.git("main", &["config", "deliver.reviewer", &reader]);
        let done = delivery.deliver();
        assert!(!done.status.success());
        assert!(String::from_utf8_lossy(&done.stderr).contains("got a commit"));
        assert!(!delivery.calls().contains("pr create"));
    }

    #[test]
    fn a_reason_given_to_the_reader_never_reaches_the_checks_of_the_delivery() {
        let delivery = unopened("reason");
        let hooks = delivery.folder.join("hooks");
        let seen = delivery.folder.join("seen");
        std::fs::create_dir_all(&hooks).unwrap();
        let hook = hooks.join("pre-commit");
        std::fs::write(&hook, format!("#!/bin/sh\nenv >'{}'\n", seen.display())).unwrap();
        let chmod = Command::new("chmod").arg("+x").arg(&hook).status();
        assert!(chmod.unwrap().success());
        let hooks = hooks.to_string_lossy();
        delivery.git("main", &["config", "core.hooksPath", &hooks]);
        let done = delivery.deliver_with(&[
            ("DELIVER_MERGE", "no"),
            ("DELIVER_WHY", "a copy"),
            ("MAKEFLAGS", " -- DELIVER_WHY=a\\ copy"),
        ]);
        assert!(done.status.success(), "{done:?}");
        let seen = std::fs::read_to_string(seen).unwrap();
        assert!(!seen.contains("DELIVER_WHY"), "{seen}");
    }

    #[test]
    fn a_delivery_waits_for_the_one_running_on_this_machine() {
        let delivery = unopened("queued");
        let queue = delivery.folder.join("main/.git/deliver.lock");
        let held = delivery.folder.join("held");
        let tool = if std::path::Path::new("/usr/bin/lockf").exists() {
            vec!["lockf", "-k"]
        } else {
            vec!["flock"]
        };
        let mut running = Command::new(tool[0])
            .args(&tool[1..])
            .arg(&queue)
            .args(["sh", "-c", ": >\"$0\"; read -r _"])
            .arg(&held)
            .stdin(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        while !held.exists() {
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        let mut waiting = delivery
            .delivery(&[("DELIVER_MERGE", "no")])
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        std::thread::sleep(std::time::Duration::from_millis(1500));
        let early = waiting.try_wait().unwrap();
        let asked = delivery.calls();
        drop(running.stdin.take());
        running.wait().unwrap();
        let done = waiting.wait_with_output().unwrap();
        assert!(early.is_none() && asked.is_empty(), "{early:?} {asked}");
        assert!(done.status.success(), "{done:?}");
        let said = String::from_utf8_lossy(&done.stdout);
        assert!(said.contains("change goes next"), "{said}");
        assert!(delivery.calls().contains("pr create"));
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
