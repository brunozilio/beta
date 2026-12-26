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
            self.read_at("tree", settings)
        }

        fn read_at(&self, at: &str, settings: &[(&str, &str)]) -> Output {
            let mut command = Command::new("sh");
            Self::bare(&mut command)
                .arg(rules::root().join("scripts/review.sh"))
                .current_dir(self.folder.join(at))
                .env_remove("DELIVER_REVIEW")
                .env_remove("DELIVER_WHY")
                .env_remove("REVIEW_ROUNDS")
                .env_remove("REVIEW_WAIT")
                .env_remove("REVIEW_BYTES")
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
    fn a_serious_point_stops_each_delivery_until_it_is_fixed() {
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
        assert!(!change.read());
        change.commit("three");
        change.answers(CLEAN);
        assert!(change.read());
        assert_eq!(change.outcomes(), ["serious", "serious", "clean"]);
    }

    #[test]
    fn a_commit_with_open_points_is_not_read_again_in_search_of_a_kinder_answer() {
        if !has_jq() {
            return;
        }
        let change = Change::open("same");
        change.answers(GRAVE);
        assert!(!change.read());
        change.answers(CLEAN);
        let again = change.read_with(&[]);
        assert!(!again.status.success());
        assert!(String::from_utf8_lossy(&again.stdout).contains("Loses the file"));
        assert_eq!(change.outcomes(), ["serious"]);
    }

    #[test]
    fn open_points_hold_with_no_reader_too() {
        if !has_jq() {
            return;
        }
        let change = Change::open("unset");
        change.answers(GRAVE);
        assert!(!change.read());
        change.git("tree", &["config", "--unset", "deliver.reviewer"]);
        assert!(!change.read());
        let refused = change.read_with(&[("DELIVER_REVIEW", "no")]);
        assert!(!refused.status.success());
        assert_eq!(change.outcomes(), ["serious"]);
    }

    #[test]
    fn two_deliveries_of_one_commit_at_once_share_one_read_even_from_two_worktrees() {
        if !has_jq() {
            return;
        }
        let change = Change::open("together");
        std::fs::write(change.folder.join("answer"), GRAVE).unwrap();
        let folder = change.folder.to_string_lossy();
        let reader = format!("sh -c 'cat >/dev/null; sleep 2; cat \"{folder}/answer\"'");
        change.git("tree", &["config", "deliver.reviewer", &reader]);
        change.git("tree", &["worktree", "add", "-q", "-b", "twin", "../twin"]);
        let change = &change;
        let went = std::thread::scope(|scope| {
            let both = ["tree", "twin"].map(|at| scope.spawn(move || change.read_at(at, &[])));
            both.map(|one| one.join().unwrap().status.success())
        });
        assert_eq!(went, [false, false]);
        assert_eq!(change.outcomes(), ["serious"]);
    }

    #[test]
    fn a_stop_whose_points_were_not_kept_is_read_again() {
        if !has_jq() {
            return;
        }
        let change = Change::open("older");
        change.answers(GRAVE);
        assert!(!change.read());
        for kept in std::fs::read_dir(change.folder.join("tree/.git/reviews")).unwrap() {
            std::fs::remove_file(kept.unwrap().path()).unwrap();
        }
        let again = change.read_with(&[]);
        assert!(!again.status.success());
        assert!(String::from_utf8_lossy(&again.stdout).contains("Loses the file"));
        assert_eq!(change.outcomes(), ["serious", "serious"]);
    }

    #[test]
    fn a_reason_lets_the_points_already_read_go_and_is_kept() {
        if !has_jq() {
            return;
        }
        let change = Change::open("why");
        change.answers(GRAVE);
        let why = [("DELIVER_WHY", " the file\tis a\ncopy ")];
        assert!(!change.read_with(&why).status.success());
        assert!(!change.read_with(&[("DELIVER_WHY", " \n")]).status.success());
        assert!(change.read_with(&why).status.success());
        assert!(change.read());
        assert_eq!(change.outcomes(), ["serious", "dismissed"]);
        let log = std::fs::read_to_string(change.folder.join("tree/.git/reviews.tsv")).unwrap();
        assert!(
            log.ends_with("\tdismissed\t1\t0\t0\tthe file is a copy\n"),
            "{log}"
        );
        change.commit("two");
        assert!(!change.read_with(&why).status.success());
    }

    #[test]
    fn after_three_stops_a_new_commit_goes_unread_and_the_same_one_does_not() {
        if !has_jq() {
            return;
        }
        let change = Change::open("rounds");
        change.answers(GRAVE);
        for text in ["two", "three", "four"] {
            change.commit(text);
            assert!(!change.read());
        }
        assert!(!change.read());
        change.commit("five");
        assert!(change.read());
        assert_eq!(
            change.outcomes(),
            ["serious", "serious", "serious", "spent"]
        );
    }

    #[test]
    fn the_stops_of_another_branch_with_the_same_name_do_not_count() {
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
        let done = change.read_with(&[]);
        assert!(!done.status.success());
        assert!(String::from_utf8_lossy(&done.stderr).contains("read 1 of 3"));
    }

    #[test]
    fn a_commit_made_while_it_is_read_has_to_be_read_too() {
        if !has_jq() {
            return;
        }
        let change = Change::open("moved");
        std::fs::write(change.folder.join("answer"), CLEAN).unwrap();
        let folder = change.folder.to_string_lossy();
        let reader = format!(
            "sh -c 'cat >/dev/null; git commit -q --allow-empty -m late; cat \"{folder}/answer\"'"
        );
        change.git("tree", &["config", "deliver.reviewer", &reader]);
        let done = change.read_with(&[]);
        assert!(!done.status.success());
        assert!(String::from_utf8_lossy(&done.stderr).contains("while it was read"));
        assert!(change.outcomes().is_empty());
    }

    #[test]
    fn a_reader_past_its_time_is_ended_with_what_it_started() {
        if !has_jq() {
            return;
        }
        let change = Change::open("children");
        let folder = change.folder.to_string_lossy();
        let reader = format!("sh -c 'sleep 60 & echo $! >\"{folder}/child\"; wait'");
        change.git("tree", &["config", "deliver.reviewer", &reader]);
        assert!(change.read_with(&[("REVIEW_WAIT", "2")]).status.success());
        let child = std::fs::read_to_string(change.folder.join("child")).unwrap();
        let alive = Command::new("kill").args(["-0", child.trim()]).output();
        assert!(!alive.unwrap().status.success());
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
