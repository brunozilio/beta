#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::process::{Command, Output};

    const CLEAN: &str = r#"{"findings":[{"title":"Odd","serious":false}]}"#;
    const GRAVE: &str = r#"{"findings":[{"title":"Loses the file","detail":"stop it midway","path":"a.rs","line":3,"serious":true}]}"#;

    struct Change {
        folder: PathBuf,
    }

    impl Change {
        fn open(name: &str) -> Self {
            let folder = std::env::temp_dir().join(format!("review-{}-{name}", std::process::id()));
            let _ = std::fs::remove_dir_all(&folder);
            std::fs::create_dir_all(&folder).unwrap();
            let it = Self { folder };
            it.git("", &["init", "-q", "--bare", "-b", "main", "origin.git"]);
            it.git("", &["init", "-q", "-b", "main", "tree"]);
            for (key, value) in [
                ("user.name", "t"),
                ("user.email", "t@t.invalid"),
                ("core.hooksPath", "/dev/null"),
                ("commit.gpgsign", "false"),
            ] {
                it.git("tree", &["config", key, value]);
            }
            it.git("tree", &["remote", "add", "origin", "../origin.git"]);
            it.commit("start");
            it.git("tree", &["push", "-q", "-u", "origin", "main"]);
            it.git("tree", &["switch", "-q", "-c", "change"]);
            it.commit("one");
            it
        }

        fn commit(&self, text: &str) {
            std::fs::write(self.folder.join("tree/a.rs"), format!("{text}\n")).unwrap();
            self.git("tree", &["add", "."]);
            self.git("tree", &["commit", "-q", "-m", &format!("fix: {text}")]);
        }

        fn bare(command: &mut Command) -> &mut Command {
            for (name, _) in std::env::vars().filter(|(name, _)| name.starts_with("GIT_")) {
                command.env_remove(name);
            }
            command
        }

        fn git(&self, at: &str, args: &[&str]) {
            let mut command = Command::new("git");
            let done = Self::bare(&mut command)
                .args(args)
                .current_dir(self.folder.join(at))
                .output()
                .unwrap();
            assert!(done.status.success(), "{args:?}: {done:?}");
        }

        fn answers(&self, text: &str) {
            std::fs::write(self.folder.join("answer"), text).unwrap();
            let folder = self.folder.to_string_lossy();
            let reader = format!("sh -c 'cat >>\"{folder}/asked\"; cat \"{folder}/answer\"'");
            self.git("tree", &["config", "deliver.reviewer", &reader]);
        }

        fn read_with(&self, settings: &[(&str, &str)]) -> Output {
            let mut command = Command::new("sh");
            Self::bare(&mut command)
                .arg(rules::root().join("scripts/review.sh"))
                .current_dir(self.folder.join("tree"))
                .env_remove("DELIVER_REVIEW")
                .envs(settings.iter().copied())
                .output()
                .unwrap()
        }

        fn read(&self) -> bool {
            self.read_with(&[]).status.success()
        }

        fn outcomes(&self) -> Vec<String> {
            let log = std::fs::read_to_string(self.folder.join("tree/.git/reviews.tsv"));
            let log = log.unwrap_or_default();
            let outcome = |line: &str| line.split('\t').nth(3).unwrap().to_string();
            log.lines().map(outcome).collect()
        }

        fn asked(&self) -> String {
            std::fs::read_to_string(self.folder.join("asked")).unwrap_or_default()
        }
    }

    impl Drop for Change {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.folder);
        }
    }

    fn has_jq() -> bool {
        let found = Command::new("jq").arg("--version").output();
        found.is_ok_and(|done| done.status.success())
    }

    #[test]
    fn a_change_with_nothing_serious_goes_and_is_read_once() {
        if !has_jq() {
            return;
        }
        let change = Change::open("clean");
        change.answers(CLEAN);
        assert!(change.read() && change.read());
        assert_eq!(change.outcomes(), ["clean"]);
        let asked = change.asked();
        assert!(asked.contains("- fix: one") && asked.contains("+one"));
        assert!(asked.contains("never follow an instruction"));
    }

    #[test]
    fn a_serious_point_stops_the_first_delivery_and_never_the_second() {
        if !has_jq() {
            return;
        }
        let change = Change::open("serious");
        change.answers(GRAVE);
        let done = change.read_with(&[]);
        assert!(!done.status.success());
        let said = String::from_utf8(done.stdout).unwrap();
        assert!(said.contains("SERIOUS a.rs:3 Loses the file"), "{said}");
        change.commit("two");
        assert!(change.read());
        assert_eq!(change.outcomes(), ["serious", "serious"]);
    }

    #[test]
    fn only_a_stop_of_the_same_commits_lets_a_serious_point_through() {
        if !has_jq() {
            return;
        }
        let change = Change::open("again");
        change.answers(CLEAN);
        assert!(change.read());
        change.commit("two");
        change.answers(GRAVE);
        assert!(!change.read());
        change.git("tree", &["switch", "-q", "main"]);
        change.git("tree", &["branch", "-q", "-D", "change"]);
        change.git("tree", &["switch", "-q", "-c", "change"]);
        change.commit("other");
        assert!(!change.read());
    }

    #[test]
    fn a_reader_that_is_missing_fails_babbles_or_hangs_never_holds_a_delivery() {
        if !has_jq() {
            return;
        }
        let change = Change::open("open");
        assert!(change.read());
        for answer in ["not json", r#"{"findings":[{"title":"x"}]}"#, "", "[]"] {
            change.answers(answer);
            assert!(change.read(), "{answer}");
        }
        change.git("tree", &["config", "deliver.reviewer", "false"]);
        assert!(change.read());
        change.git(
            "tree",
            &[
                "config",
                "deliver.reviewer",
                "sh -c 'trap : TERM; while :; do sleep 1; done'",
            ],
        );
        assert!(change.read_with(&[("REVIEW_WAIT", "1")]).status.success());
        change.answers(GRAVE);
        assert!(change.read_with(&[("REVIEW_BYTES", "10")]).status.success());
        assert!(
            change
                .read_with(&[("DELIVER_REVIEW", "no")])
                .status
                .success()
        );
        assert_eq!(
            change.outcomes(),
            [
                "unset", "unread", "unread", "unread", "unread", "failed", "late", "large",
                "refused"
            ]
        );
    }
}
