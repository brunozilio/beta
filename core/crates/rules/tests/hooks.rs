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

        fn stop(&self) -> Option<i32> {
            let script = concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../../.claude/hooks/check.sh"
            );
            let mut child = clean("sh", &self.0)
                .arg(script)
                .env("CLAUDE_PROJECT_DIR", &self.0)
                .stdin(Stdio::piped())
                .stderr(Stdio::null())
                .spawn()
                .unwrap();
            child.stdin.take().unwrap().write_all(b"{}").unwrap();
            child.wait().unwrap().code()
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

    #[test]
    fn a_checkout_without_changes_is_not_checked() {
        let checkout = Checkout::new("clean");
        assert_eq!(checkout.stop(), Some(0));
        assert_eq!(checkout.runs(), 0);
    }

    #[test]
    fn a_change_that_passed_is_not_checked_again_until_the_files_change() {
        let checkout = Checkout::new("once");
        checkout.write("code", "two");
        assert_eq!(checkout.stop(), Some(0));
        assert_eq!(checkout.stop(), Some(0));
        assert_eq!(checkout.runs(), 1);
        checkout.write("code", "three");
        assert_eq!(checkout.stop(), Some(0));
        assert_eq!(checkout.runs(), 2);
        checkout.write("untracked", "new");
        assert_eq!(checkout.stop(), Some(0));
        assert_eq!(checkout.runs(), 3);
    }

    #[test]
    fn a_change_that_failed_is_checked_again() {
        let checkout = Checkout::new("failed");
        checkout.write("broken", "");
        assert_eq!(checkout.stop(), Some(2));
        assert_eq!(checkout.stop(), Some(2));
        assert_eq!(checkout.runs(), 2);
    }
}
