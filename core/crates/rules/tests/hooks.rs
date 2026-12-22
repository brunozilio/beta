#[cfg(test)]
mod tests {
    use std::fs;
    use std::io::Write;
    use std::path::{Path, PathBuf};
    use std::process::{Command, Stdio};

    struct Checkout(PathBuf);

    impl Drop for Checkout {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    impl Checkout {
        fn new(name: &str) -> Self {
            let folder =
                std::env::temp_dir().join(format!("check-hook-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&folder);
            fs::create_dir_all(&folder).unwrap();
            let checkout = Self(folder);
            checkout.write(
                "Makefile",
                "check:\n\t@echo run >> runs\n\t@test ! -f broken\n",
            );
            checkout.write(".gitignore", "runs\n");
            checkout.write("code", "one");
            checkout.git(&["init", "-q"]);
            checkout.git(&["add", "-A"]);
            checkout.git(&[
                "-c",
                "user.name=t",
                "-c",
                "user.email=t@t.invalid",
                "-c",
                "commit.gpgsign=false",
                "-c",
                "core.hooksPath=/dev/null",
                "commit",
                "-qm",
                "start",
            ]);
            checkout
        }

        fn write(&self, name: &str, text: &str) {
            fs::write(self.0.join(name), text).unwrap();
        }

        fn git(&self, args: &[&str]) {
            assert!(clean("git", &self.0).args(args).status().unwrap().success());
        }

        fn hook(&self, name: &str, input: &str) -> Option<i32> {
            let script = format!(
                "{}/../../../.claude/hooks/{name}",
                env!("CARGO_MANIFEST_DIR")
            );
            let mut child = clean("sh", &std::env::temp_dir())
                .arg(script)
                .env("CLAUDE_PROJECT_DIR", &self.0)
                .stdin(Stdio::piped())
                .stderr(Stdio::null())
                .spawn()
                .unwrap();
            child
                .stdin
                .take()
                .unwrap()
                .write_all(input.as_bytes())
                .unwrap();
            child.wait().unwrap().code()
        }

        fn edit(&self, session: &str, name: &str, text: &str) {
            self.write(name, text);
            let file = self.0.join(name);
            let input = format!(
                r#"{{"session_id":"{session}","tool_input":{{"file_path":"{}"}}}}"#,
                file.display()
            );
            assert_eq!(self.hook("format.sh", &input), Some(0));
        }

        fn stop(&self, session: &str) -> Option<i32> {
            self.stop_in(session, &std::env::temp_dir())
        }

        fn stop_in(&self, session: &str, cwd: &Path) -> Option<i32> {
            let input = format!(r#"{{"session_id":"{session}","cwd":"{}"}}"#, cwd.display());
            self.hook("check.sh", &input)
        }

        fn runs(&self) -> usize {
            fs::read_to_string(self.0.join("runs")).map_or(0, |text| text.lines().count())
        }
    }

    fn clean(program: &str, folder: &Path) -> Command {
        let mut command = Command::new(program);
        command.current_dir(folder);
        for name in ["GIT_DIR", "GIT_INDEX_FILE", "GIT_WORK_TREE", "GIT_PREFIX"] {
            command.env_remove(name);
        }
        command
    }

    fn ready() -> bool {
        Command::new("jq")
            .arg("--version")
            .stdout(Stdio::null())
            .status()
            .is_ok_and(|status| status.success())
    }

    #[test]
    fn a_checkout_without_changes_is_not_checked() {
        let checkout = Checkout::new("clean");
        assert_eq!(checkout.stop_in("a", &checkout.0), Some(0));
        assert_eq!(checkout.runs(), 0);
    }

    #[test]
    fn a_change_that_passed_is_not_checked_again_until_the_files_change() {
        if !ready() {
            return;
        }
        let checkout = Checkout::new("once");
        checkout.edit("a", "code", "two");
        assert_eq!(checkout.stop("a"), Some(0));
        assert_eq!(checkout.stop("a"), Some(0));
        assert_eq!(checkout.runs(), 1);
        checkout.edit("a", "code", "three");
        assert_eq!(checkout.stop("a"), Some(0));
        assert_eq!(checkout.runs(), 2);
        checkout.edit("a", "untracked", "new");
        assert_eq!(checkout.stop("a"), Some(0));
        assert_eq!(checkout.runs(), 3);
    }

    #[test]
    fn a_change_that_failed_is_checked_again() {
        if !ready() {
            return;
        }
        let checkout = Checkout::new("failed");
        checkout.edit("a", "broken", "");
        assert_eq!(checkout.stop("a"), Some(2));
        assert_eq!(checkout.stop("a"), Some(2));
        assert_eq!(checkout.runs(), 2);
    }

    #[test]
    fn a_change_another_session_made_is_left_to_that_session() {
        if !ready() {
            return;
        }
        let checkout = Checkout::new("other");
        checkout.edit("a", "broken", "");
        assert_eq!(checkout.stop("b"), Some(0));
        assert_eq!(checkout.runs(), 0);
        assert_eq!(checkout.stop("a"), Some(2));
        assert_eq!(checkout.runs(), 1);
    }

    #[test]
    fn a_change_made_by_a_command_is_checked_by_a_session_working_in_that_checkout() {
        if !ready() {
            return;
        }
        let checkout = Checkout::new("inside");
        checkout.write("code", "two");
        assert_eq!(checkout.stop("a"), Some(0));
        assert_eq!(checkout.runs(), 0);
        assert_eq!(checkout.stop_in("a", &checkout.0), Some(0));
        assert_eq!(checkout.runs(), 1);
    }
}
