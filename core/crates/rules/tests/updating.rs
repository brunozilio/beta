#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::process::{Command, Output, Stdio};

    const TOOLS: [(&str, &str); 8] = [
        (
            "uname",
            "if [ \"$1\" = -m ]; then echo x86_64; else echo Linux; fi\n",
        ),
        ("sudo", "exec \"$@\"\n"),
        ("flock", "echo locked >>\"$ROOT/log\"\n"),
        (
            "systemctl",
            "case \"$1\" in restart) echo \"restart $(sed -n 's/^# //p' \"$ROOT/bin/thing\")\" >>\"$ROOT/log\" ;; esac\n",
        ),
        (
            "curl",
            "for each in \"$@\"; do case \"$each\" in https://*) url=$each ;; esac; done\n\
             case \"$*\" in\n\
             *url_effective*) echo \"https://x.invalid/tag/$(cat \"$ROOT/latest\")\" ;;\n\
             *https://*) while [ \"$1\" != -o ]; do shift; done; cp \"$ROOT/web/${url##*/}\" \"$2\" ;;\n\
             esac\n",
        ),
        ("sha256sum", "echo \"$(cksum <\"$1\" | tr ' ' '-')  $1\"\n"),
        (
            "sleep",
            "echo \"sleep $1\" >>\"$ROOT/log\"\n[ ! -e \"$ROOT/meanwhile\" ] || . \"$ROOT/meanwhile\"\n",
        ),
        ("runuser", "exit 9\n"),
    ];

    const KNOWS: &str =
        "[ \"$*\" = 'daemon busy' ] || exit 1\necho asked >>\"$ROOT/log\"\ncat \"$ROOT/busy\"\n";

    struct Server {
        root: PathBuf,
    }

    impl Server {
        fn open(name: &str, installed: &str) -> Server {
            let root = std::env::temp_dir().join(format!("update-{}-{name}", std::process::id()));
            let _ = std::fs::remove_dir_all(&root);
            for folder in ["stub", "bin", "web", "units", "run"] {
                std::fs::create_dir_all(root.join(folder)).unwrap();
            }
            let it = Server { root };
            for (tool, body) in TOOLS {
                it.program(&format!("stub/{tool}"), body);
            }
            it.program("bin/thing", installed);
            let who = it.ran(Command::new("id").arg("-un"));
            it.write("units/thing.service", &format!("User={who}"));
            it.write("busy", "0\n");
            it.release("v0.2.0");
            it
        }

        fn write(&self, name: &str, text: &str) {
            std::fs::write(self.root.join(name), text).unwrap();
        }

        fn program(&self, name: &str, body: &str) {
            self.write(name, &format!("#!/bin/sh\n{body}"));
            self.ran(Command::new("chmod").arg("+x").arg(self.root.join(name)));
        }

        fn ran(&self, command: &mut Command) -> String {
            let done = command.output().unwrap();
            assert!(done.status.success(), "{command:?}: {done:?}");
            String::from_utf8(done.stdout).unwrap()
        }

        fn release(&self, version: &str) {
            let built = format!("thing-{version}-x86_64-unknown-linux-musl");
            std::fs::create_dir_all(self.root.join("web").join(&built)).unwrap();
            let program = format!("web/{built}/thing");
            self.program(&program, &format!("# {version}\n{KNOWS}"));
            let line = format!(
                "cd web && tar -czf {built}.tar.gz {built} && cksum <{built}.tar.gz | tr ' ' '-' >{built}.tar.gz.sha256"
            );
            let mut shell = Command::new("sh");
            self.ran(shell.args(["-c", &line]).current_dir(&self.root));
            self.write("latest", version);
        }

        fn update(&self, words: &[&str], variables: &[(&str, &str)]) -> (String, Vec<String>) {
            let done = self.tried(words, variables);
            assert!(done.status.success(), "{done:?}");
            let log = std::fs::read_to_string(self.root.join("log")).unwrap_or_default();
            let _ = std::fs::remove_file(self.root.join("log"));
            let log = log.lines().map(str::to_string).collect();
            (String::from_utf8(done.stdout).unwrap(), log)
        }

        fn tried(&self, words: &[&str], variables: &[(&str, &str)]) -> Output {
            let root = self.root.to_string_lossy();
            let script = std::fs::read_to_string(rules::root().join("scripts/install.sh")).unwrap();
            let script = script
                .replace("@name@", "thing")
                .replace("@repository@", "someone/thing")
                .replace("/etc/systemd/system", &format!("{root}/units"))
                .replace("/run/systemd/system", &format!("{root}/run"))
                .replace("/usr/local/bin", &format!("{root}/bin"));
            self.write("install.sh", &script);
            let path = std::env::var("PATH").unwrap_or_default();
            let mut command = Command::new("sh");
            for name in ["VERSION", "UPDATE_NEWER", "UPDATE_WAIT", "UPDATE_PAUSE"] {
                command.env_remove(name);
            }
            command
                .arg(self.root.join("install.sh"))
                .arg("update")
                .args(words)
                .env("PATH", format!("{root}/stub:{path}"))
                .env("ROOT", &*root)
                .env("INSTALL_FROM", "https://x.invalid")
                .envs(variables.iter().copied())
                .stdin(Stdio::null())
                .output()
                .unwrap()
        }
    }

    impl Drop for Server {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.root);
        }
    }

    fn count(log: &[String], wanted: &str) -> usize {
        log.iter().filter(|line| line.starts_with(wanted)).count()
    }

    #[test]
    fn a_server_with_nothing_under_way_is_updated_at_once_and_only_once() {
        let server = Server::open("idle", KNOWS);
        let (said, log) = server.update(&[], &[]);
        assert_eq!(log, ["asked", "locked", "restart v0.2.0"]);
        assert!(said.ends_with("thing v0.2.0 is running.\n"), "{said}");
        let (_, again) = server.update(&[], &[]);
        assert_eq!(count(&again, "restart"), 0, "{again:?}");
    }

    #[test]
    fn a_busy_server_is_waited_for_and_said_once_with_the_count_alone() {
        let server = Server::open("busy", KNOWS);
        server.write("busy", "2\n");
        server.write(
            "meanwhile",
            "[ \"$(grep -c sleep \"$ROOT/log\")\" -lt 3 ] || echo 0 >\"$ROOT/busy\"\n",
        );
        let (said, log) = server.update(&[], &[]);
        assert_eq!(count(&log, "sleep 15"), 3, "{log:?}");
        assert_eq!(said.matches("2 tasks under way").count(), 1, "{said}");
        assert!(said.contains("30 minutes") && said.contains("--now"));
        assert_eq!(log[log.len() - 3..], ["asked", "locked", "restart v0.2.0"]);
    }

    #[test]
    fn when_the_time_is_over_it_updates_anyway_and_says_so() {
        let server = Server::open("over", KNOWS);
        server.write("busy", "1\n");
        let (said, log) = server.update(&[], &[("UPDATE_WAIT", "60")]);
        assert_eq!(count(&log, "sleep"), 4, "{log:?}");
        assert!(said.contains("Updating with 1 task still under way."));
        assert_eq!(count(&log, "restart v0.2.0"), 1);
    }

    #[test]
    fn a_person_in_a_hurry_does_not_wait() {
        let server = Server::open("now", KNOWS);
        server.write("busy", "4\n");
        let (said, log) = server.update(&["--now"], &[]);
        assert_eq!((count(&log, "sleep"), count(&log, "restart")), (0, 1));
        assert!(said.contains("4 tasks still under way"), "{said}");
    }

    #[test]
    fn an_installed_version_that_does_not_know_the_question_is_updated_as_before() {
        let server = Server::open("older", "echo 'error: use status' >&2\nexit 1\n");
        let (_, log) = server.update(&[], &[]);
        assert_eq!(log, ["locked", "restart v0.2.0"]);
    }

    #[test]
    fn a_release_published_while_it_waits_is_the_only_one_installed() {
        for (name, variables, wanted) in [
            ("newer", vec![], "v0.10.0"),
            (
                "asked-newer",
                vec![("VERSION", "v0.2.0"), ("UPDATE_NEWER", "yes")],
                "v0.10.0",
            ),
            ("pinned", vec![("VERSION", "v0.2.0")], "v0.2.0"),
        ] {
            let server = Server::open(name, KNOWS);
            server.release("v0.10.0");
            server.write("latest", "v0.2.0");
            server.write("busy", "1\n");
            server.write(
                "meanwhile",
                "echo 0 >\"$ROOT/busy\"\necho v0.10.0 >\"$ROOT/latest\"\n",
            );
            let (said, log) = server.update(&[], &variables);
            assert_eq!(count(&log, "restart"), 1, "{log:?}");
            assert_eq!(count(&log, &format!("restart {wanted}")), 1, "{log:?}");
            assert!(said.contains(&format!("{wanted} is running")), "{said}");
        }
    }

    #[test]
    fn an_update_that_finds_another_one_did_the_work_restarts_nothing() {
        let server = Server::open("twice", KNOWS);
        server.write("busy", "1\n");
        server.write(
            "meanwhile",
            "echo 0 >\"$ROOT/busy\"\ncp \"$ROOT\"/web/thing-v0.2.0-x86_64-unknown-linux-musl/thing \"$ROOT/bin/thing\"\n",
        );
        let (_, log) = server.update(&[], &[]);
        assert_eq!((count(&log, "locked"), count(&log, "restart")), (1, 0));
    }

    #[test]
    fn stopping_it_while_it_waits_changes_nothing() {
        let server = Server::open("stopped", KNOWS);
        server.write("busy", "1\n");
        server.write("meanwhile", "kill -INT $PPID\n");
        assert_eq!(server.tried(&[], &[]).status.code(), Some(130));
        let log = std::fs::read_to_string(server.root.join("log")).unwrap();
        assert_eq!(log, "asked\nsleep 15\n");
        let kept = std::fs::read_to_string(server.root.join("bin/thing")).unwrap();
        assert_eq!(kept, format!("#!/bin/sh\n{KNOWS}"));
    }
}
