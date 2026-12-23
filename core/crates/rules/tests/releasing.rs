#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::process::{Command, Output};

    const GH: &str = r#"#!/bin/sh
echo "gh $*" >>"$STUB/log"
case "$1 $2" in
  "pr list") [ ! -e "$STUB/open" ] || echo https://g/1 ;;
  "pr create") touch "$STUB/open"; echo https://g/1 ;;
  "pr merge")
    if [ -e "$STUB/refuse" ]; then rm "$STUB/refuse"; exit 1; fi
    git push -q origin HEAD:main
    git rev-parse HEAD >"$STUB/merged" ;;
  "pr view") cat "$STUB/merged" ;;
  "pr close") rm "$STUB/open" ;;
esac
"#;

    struct Repository {
        folder: PathBuf,
    }

    impl Repository {
        fn open(name: &str) -> Self {
            let folder =
                std::env::temp_dir().join(format!("release-{}-{name}", std::process::id()));
            let _ = std::fs::remove_dir_all(&folder);
            for each in ["stub", "work"] {
                std::fs::create_dir_all(folder.join(each)).unwrap();
            }
            let it = Self { folder };
            for (tool, body) in [("gh", GH), ("cargo", "#!/bin/sh\ntouch Cargo.lock\n")] {
                let path = it.folder.join("stub").join(tool);
                std::fs::write(&path, body).unwrap();
                it.ran(Command::new("chmod").arg("+x").arg(path));
            }
            it.git(&["init", "-q", "--bare", "-b", "main", "../origin"]);
            it.git(&["init", "-q", "-b", "main"]);
            for (key, value) in [
                ("user.name", "t"),
                ("user.email", "t@t.invalid"),
                ("core.hooksPath", "/dev/null"),
                ("commit.gpgsign", "false"),
                ("tag.gpgsign", "false"),
            ] {
                it.git(&["config", key, value]);
            }
            it.git(&["remote", "add", "origin", "../origin"]);
            it.version("0.1.0");
            it.commit("chore(release): v0.1.0");
            it.git(&["tag", "-a", "v0.1.0", "-m", "v0.1.0"]);
            it.git(&["push", "-q", "origin", "v0.1.0"]);
            it
        }

        fn version(&self, version: &str) {
            let text = format!("version = \"{version}\"\n");
            std::fs::write(self.folder.join("work/Cargo.toml"), text).unwrap();
        }

        fn commit(&self, subject: &str) {
            self.git(&["add", "."]);
            self.git(&["commit", "-q", "--allow-empty", "-m", subject]);
            self.git(&["push", "-q", "origin", "HEAD:main"]);
        }

        fn command(&self, program: &str) -> Command {
            let mut command = Command::new(program);
            for (name, _) in std::env::vars().filter(|(name, _)| name.starts_with("GIT_")) {
                command.env_remove(name);
            }
            let stub = self.folder.join("stub");
            let path = std::env::var("PATH").unwrap_or_default();
            command
                .env("PATH", format!("{}:{path}", stub.display()))
                .env("STUB", stub)
                .env("RELEASE_PAUSE", "0")
                .env("RELEASE_TRIES", "2")
                .env_remove("BUMP")
                .current_dir(self.folder.join("work"));
            command
        }

        fn ran(&self, command: &mut Command) -> Output {
            let done = command.output().unwrap();
            assert!(done.status.success(), "{command:?}: {done:?}");
            done
        }

        fn git(&self, args: &[&str]) -> String {
            let done = self.ran(self.command("git").args(args));
            String::from_utf8(done.stdout).unwrap().trim().to_string()
        }

        fn release(&self) -> String {
            let script = rules::root().join("scripts/release.sh");
            let done = self.ran(self.command("sh").arg(script));
            String::from_utf8(done.stdout).unwrap()
        }

        fn calls(&self) -> String {
            std::fs::read_to_string(self.folder.join("stub/log")).unwrap_or_default()
        }
    }

    impl Drop for Repository {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.folder);
        }
    }

    #[test]
    fn what_was_merged_without_a_delivery_is_bumped_tagged_and_built_once() {
        let it = Repository::open("bumped");
        it.commit("fix: one");
        it.commit("feat: two");
        assert!(it.release().contains("released v0.2.0"));
        let at = |name: &str| it.git(&["ls-remote", "origin", name]);
        assert_eq!(
            at("refs/tags/v0.2.0^{}").split('\t').next(),
            at("refs/heads/main").split('\t').next()
        );
        assert!(at("refs/heads/release/next").is_empty());
        assert_eq!(
            it.git(&["show", "v0.2.0:Cargo.toml"]),
            "version = \"0.2.0\""
        );
        let notes = it.git(&["tag", "-l", "--format=%(contents:body)", "v0.2.0"]);
        assert_eq!(notes, "- feat: two\n- fix: one");
        let built = "gh workflow run release.yml --ref main -f tag=v0.2.0 -f latest=true";
        assert!(it.calls().contains(built), "{}", it.calls());
        assert!(it.release().contains("already holds everything"));
        assert_eq!(it.calls().matches("workflow run").count(), 1);
    }

    #[test]
    fn a_version_still_without_its_tag_is_left_to_the_delivery_that_made_it() {
        let it = Repository::open("delivered");
        it.version("0.1.1");
        it.commit("fix: one");
        std::fs::write(it.folder.join("stub/open"), "").unwrap();
        assert!(it.release().contains("being delivered"));
        assert!(!it.calls().contains("pr create") && it.calls().contains("pr close"));
    }

    #[test]
    fn a_merge_github_refuses_is_tried_again_from_main_with_the_same_pull_request() {
        let it = Repository::open("again");
        it.commit("fix: one");
        std::fs::write(it.folder.join("stub/refuse"), "").unwrap();
        assert!(it.release().contains("released v0.1.1"));
        assert_eq!(it.calls().matches("pr create").count(), 1);
        assert_eq!(it.calls().matches("pr merge").count(), 2);
    }
}
