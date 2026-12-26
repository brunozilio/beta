#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};
    use std::process::{Command, Output};
    use std::time::{Duration, Instant};

    const TOOLS: [(&str, &str); 6] = [
        (
            "curl",
            "for last; do :; done\necho \"seen $last\" >>\"$STUB/seen\"\n[ -e \"$STUB/elsewhere\" ] || echo '{\"brand\":1}'\n[ ! -e \"$STUB/away\" ]\n",
        ),
        (
            "make",
            "echo \"make $*\" >>\"$STUB/log\"\n[ ! -e \"$STUB/broken\" ]\n",
        ),
        (
            "gh",
            "if [ -e \"$STUB/unpublished\" ]; then exit 1; fi\necho false\n",
        ),
        ("ssh", "echo \"ssh $*\" >>\"$STUB/log\"\n"),
        ("osascript", "exit 0\n"),
        ("nohup", "echo \"nohup $*\" >>\"$STUB/log\"\n"),
    ];

    struct Checkout {
        folder: PathBuf,
    }

    impl Checkout {
        fn open(name: &str) -> Self {
            let folder = std::env::temp_dir().join(format!("deploy-{}-{name}", std::process::id()));
            let _ = std::fs::remove_dir_all(&folder);
            std::fs::create_dir_all(folder.join("stub")).unwrap();
            std::fs::create_dir_all(folder.join("main")).unwrap();
            let folder = folder.canonicalize().unwrap();
            let it = Self { folder };
            for (tool, body) in TOOLS {
                let path = it.folder.join("stub").join(tool);
                std::fs::write(&path, format!("#!/bin/sh\n{body}")).unwrap();
                it.ran(Command::new("chmod").arg("+x").arg(path));
            }
            it.git(&["init", "-q", "-b", "main"]);
            for (key, value) in [
                ("user.name", "t"),
                ("user.email", "t@t.invalid"),
                ("core.hooksPath", "/dev/null"),
                ("commit.gpgsign", "false"),
                ("deploy.server", "someone@server.invalid"),
                ("deploy.key", "/keys/one"),
            ] {
                it.git(&["config", key, value]);
            }
            it.write("brand.toml", "name = \"thing\"\n");
            it.release("0.1.0");
            it
        }

        fn write(&self, file: &str, text: &str) {
            std::fs::write(self.folder.join(file_in(file)), text).unwrap();
        }

        fn release(&self, version: &str) {
            self.write("Cargo.toml", &format!("version = \"{version}\"\n"));
            self.git(&["add", "."]);
            self.git(&["commit", "-q", "-m", "chore: release"]);
        }

        fn mark(&self, name: &str) {
            std::fs::write(self.folder.join("stub").join(name), "").unwrap();
        }

        fn command(&self, program: impl AsRef<Path>) -> Command {
            let stub = self.folder.join("stub");
            let mut command = Command::new(program.as_ref());
            for (name, _) in std::env::vars().filter(|(name, _)| name.starts_with("GIT_")) {
                command.env_remove(name);
            }
            let path = std::env::var("PATH").unwrap_or_default();
            command
                .env("PATH", format!("{}:{path}", stub.display()))
                .env("STUB", stub)
                .env("DEPLOY_WAIT", "0")
                .env("DEPLOY_PAUSE", "0")
                .env("DEPLOY_EVERY", "0")
                .current_dir(self.folder.join("main"));
            command
        }

        fn ran(&self, command: &mut Command) -> Output {
            let done = command.output().unwrap();
            assert!(done.status.success(), "{command:?}: {done:?}");
            done
        }

        fn git(&self, args: &[&str]) {
            self.ran(self.command("git").args(args));
        }

        fn deploying(&self) -> Command {
            let mut command = self.command("sh");
            command
                .arg(rules::root().join("scripts/deploy.sh"))
                .arg(self.folder.join("main"));
            command
        }

        fn deploy(&self) -> Output {
            self.deploying().output().unwrap()
        }

        fn compiled(&self, times: usize) {
            let since = Instant::now();
            let done = || {
                self.calls()
                    .iter()
                    .filter(|call| *call == "make compile")
                    .count()
            };
            while done() < times {
                assert!(
                    since.elapsed() < Duration::from_secs(20),
                    "{:?}",
                    self.calls()
                );
                std::thread::sleep(Duration::from_millis(20));
            }
        }

        fn hook(&self, at: &str) -> String {
            let mut command = self.command(rules::root().join(".githooks/post-merge"));
            let done = self.ran(command.current_dir(self.folder.join(at)));
            String::from_utf8(done.stdout).unwrap()
        }

        fn calls(&self) -> Vec<String> {
            std::fs::read_to_string(self.folder.join("stub/log"))
                .unwrap_or_default()
                .lines()
                .map(str::to_string)
                .collect()
        }
    }

    impl Drop for Checkout {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.folder);
        }
    }

    fn file_in(file: &str) -> PathBuf {
        Path::new("main").join(file)
    }

    #[test]
    fn a_release_is_compiled_here_and_then_updates_the_server_once() {
        let checkout = Checkout::open("once");
        for _ in 0..2 {
            let done = checkout.deploy();
            assert!(done.status.success(), "{done:?}");
        }
        let calls = checkout.calls();
        assert_eq!(calls.len(), 2, "{calls:?}");
        assert_eq!(calls[0], "make compile");
        assert!(
            calls[1]
                .ends_with("-i /keys/one someone@server.invalid VERSION=v0.1.0 UPDATE_NEWER=yes thing cloud update"),
            "{calls:?}"
        );
        checkout.release("0.2.0");
        assert!(checkout.deploy().status.success());
        assert_eq!(checkout.calls().len(), 4);
    }

    #[test]
    fn releases_soon_after_an_update_are_compiled_at_once_and_reach_the_server_together() {
        let checkout = Checkout::open("together");
        assert!(checkout.deploy().status.success());
        checkout.release("0.2.0");
        let mut held = checkout.deploying();
        held.env("DEPLOY_EVERY", "6").env("DEPLOY_PAUSE", "1");
        let mut held = held.spawn().unwrap();
        checkout.compiled(2);
        checkout.release("0.3.0");
        assert!(held.wait().unwrap().success());
        let calls = checkout.calls();
        let served: Vec<_> = calls
            .iter()
            .filter(|call| call.starts_with("ssh"))
            .collect();
        assert_eq!(served.len(), 2, "{calls:?}");
        assert!(served[1].contains("VERSION=v0.3.0"), "{calls:?}");
        let compiled = calls.iter().filter(|call| *call == "make compile").count();
        assert_eq!(compiled, 3, "{calls:?}");
    }

    #[test]
    fn a_page_that_does_not_answer_from_outside_is_told_and_the_release_stays_served() {
        let checkout = Checkout::open("outside");
        checkout.git(&["config", "deploy.url", "https://page.invalid/"]);
        assert!(checkout.deploy().status.success());
        let seen = std::fs::read_to_string(checkout.folder.join("stub/seen")).unwrap();
        assert_eq!(
            seen,
            "seen https://page.invalid/\nseen https://page.invalid/api/me\n"
        );
        checkout.mark("elsewhere");
        checkout.release("0.1.1");
        assert!(!checkout.deploy().status.success());
        checkout.mark("away");
        checkout.release("0.2.0");
        let done = checkout.deploy();
        assert!(!done.status.success());
        assert!(String::from_utf8_lossy(&done.stdout).contains("does not answer from outside"));
        assert!(checkout.deploy().status.success());
    }

    #[test]
    fn a_release_that_was_never_published_leaves_the_server_alone() {
        let checkout = Checkout::open("unpublished");
        checkout.mark("unpublished");
        let done = checkout.deploy();
        assert!(!done.status.success());
        assert!(String::from_utf8_lossy(&done.stdout).contains("was not published"));
        assert_eq!(checkout.calls(), ["make compile"]);
    }

    #[test]
    fn a_compile_that_fails_still_updates_the_server_and_is_tried_again() {
        let checkout = Checkout::open("broken");
        checkout.mark("broken");
        assert!(!checkout.deploy().status.success());
        assert!(!checkout.deploy().status.success());
        let calls = checkout.calls();
        let compiled = calls.iter().filter(|call| *call == "make compile").count();
        assert_eq!((compiled, calls.len()), (2, 3), "{calls:?}");
    }

    #[test]
    fn only_a_merge_into_main_of_the_main_checkout_with_a_server_set_deploys() {
        let checkout = Checkout::open("hook");
        checkout.git(&["worktree", "add", "-q", "../tree", "-b", "change"]);
        assert_eq!(checkout.hook("tree"), "");
        assert!(checkout.hook("main").contains("deploying"));
        checkout.git(&["switch", "-q", "-c", "other"]);
        assert_eq!(checkout.hook("main"), "");
        checkout.git(&["switch", "-q", "main"]);
        checkout.git(&["config", "--unset", "deploy.server"]);
        assert_eq!(checkout.hook("main"), "");
    }
}
