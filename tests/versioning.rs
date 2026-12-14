#[cfg(test)]
mod tests {
    use std::io::Write;
    use std::process::{Command, Output, Stdio};

    const SEPARATOR: char = '\u{1f}';

    fn run(current: &str, commits: &[&str], bump: Option<&str>) -> Output {
        let script = concat!(env!("CARGO_MANIFEST_DIR"), "/scripts/version.sh");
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
    fn refuses_an_empty_log_instead_of_bumping_for_nothing() {
        let refused = run("1.2.3", &[], None);
        assert!(!refused.status.success());
        assert!(refused.stdout.is_empty());
        assert!(String::from_utf8_lossy(&refused.stderr).contains("no commits were given"));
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
        let script = concat!(env!("CARGO_MANIFEST_DIR"), "/scripts/versioned.sh");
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
}
