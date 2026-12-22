#[cfg(test)]
mod tests {
    use builtin::tools::coauthor;
    use local::shell::Shell;
    use sdk::ports::Shell as _;
    use std::path::PathBuf;

    fn folder(name: &str) -> String {
        let unique = format!("commit-hook-{name}-{}", std::process::id());
        let path: PathBuf = std::env::temp_dir().join(unique);
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).unwrap();
        path.to_string_lossy().into_owned()
    }

    fn shell(home: &str) -> Shell {
        let mut variables: Vec<(String, String)> = std::env::vars()
            .filter(|(name, _)| name == "PATH" || name == "HOME")
            .collect();
        variables.extend([
            ("GIT_AUTHOR_NAME".to_string(), "Person".to_string()),
            (
                "GIT_AUTHOR_EMAIL".to_string(),
                "person@example.com".to_string(),
            ),
            ("GIT_COMMITTER_NAME".to_string(), "Person".to_string()),
            (
                "GIT_COMMITTER_EMAIL".to_string(),
                "person@example.com".to_string(),
            ),
        ]);
        let hooks = coauthor::install(&local::files::Files, &Shell::new(variables.clone()), home);
        coauthor::hooked(&mut variables, &hooks.unwrap());
        Shell::new(variables)
    }

    fn run(shell: &Shell, repo: &str, command: &str, agent: bool) -> String {
        let mark = coauthor::mark();
        let env: &[(&str, &str)] = if agent { &[(&mark, "1")] } else { &[] };
        let output = shell.run_with(command, repo, 20_000, env).unwrap();
        assert_eq!(output.status, 0, "{command}: {}", output.text);
        output.text
    }

    #[test]
    fn a_commit_the_agent_makes_names_it_and_the_repository_hooks_still_run() {
        let home = folder("home");
        let repo = folder("repo");
        let shell = shell(&home);
        run(&shell, &repo, "git init -q", false);
        let own = "#!/bin/sh\necho \"$1\" >> \"$(git rev-parse --git-dir)/ran\"\n";
        std::fs::write(format!("{repo}/.git/hooks/commit-msg"), own).unwrap();
        run(&shell, &repo, "chmod +x .git/hooks/commit-msg", false);
        let trailer = sys::brand::trailer();

        run(
            &shell,
            &repo,
            "echo a > a && git add a && git commit -qm 'feat: a'",
            true,
        );
        let message = run(&shell, &repo, "git log -1 --format=%B", false);
        assert!(message.contains(&trailer), "{message}");
        run(
            &shell,
            &repo,
            "git commit -q --amend --no-edit --no-verify",
            true,
        );
        let message = run(&shell, &repo, "git log -1 --format=%B", false);
        assert_eq!(message.matches(&trailer).count(), 1, "{message}");

        run(
            &shell,
            &repo,
            "echo b > b && git add b && git commit -qm 'feat: b'",
            false,
        );
        let message = run(&shell, &repo, "git log -1 --format=%B", false);
        assert!(!message.contains(&trailer), "{message}");

        let ran = std::fs::read_to_string(format!("{repo}/.git/ran")).unwrap();
        assert_eq!(ran.lines().count(), 2, "{ran}");
    }

    #[test]
    fn a_repository_with_its_own_hooks_folder_keeps_it() {
        let home = folder("home-own");
        let repo = folder("repo-own");
        let shell = shell(&home);
        run(&shell, &repo, "git init -q && mkdir .githooks", false);
        run(&shell, &repo, "git config core.hooksPath .githooks", false);
        let own = "#!/bin/sh\ntouch checked\n";
        std::fs::write(format!("{repo}/.githooks/pre-commit"), own).unwrap();
        run(&shell, &repo, "chmod +x .githooks/pre-commit", false);
        run(
            &shell,
            &repo,
            "echo a > a && git add a && git commit -qm 'feat: a'",
            true,
        );
        assert!(std::path::Path::new(&format!("{repo}/checked")).exists());
        let message = run(&shell, &repo, "git log -1 --format=%B", false);
        assert!(message.contains(&sys::brand::trailer()), "{message}");
    }

    #[test]
    fn a_repository_made_with_the_hooks_on_is_a_plain_one_and_nothing_complains() {
        let home = folder("home-made");
        let repo = folder("repo-made");
        let shell = shell(&home);
        let said = run(
            &shell,
            &repo,
            "git init -q && git init -q --bare inner",
            true,
        );
        assert_eq!(said, "");
        assert_eq!(
            run(&shell, &repo, "git clone -q . copy 2>&1", true),
            "warning: You appear to have cloned an empty repository.\n"
        );
        let own = "#!/bin/sh\necho pre >> \"$(git rev-parse --git-dir)/ran\"\nexit 1\n";
        std::fs::write(format!("{repo}/.git/hooks/pre-commit"), own).unwrap();
        run(&shell, &repo, "chmod +x .git/hooks/pre-commit", false);
        let refused = "echo a > a && git add a && ! git commit -qm 'feat: a'";
        run(&shell, &repo, refused, true);
        let off = "git -c core.hooksPath=/dev/null commit -qm 'feat: a'";
        run(&shell, &repo, off, true);
        let message = run(&shell, &repo, "git log -1 --format=%B", false);
        assert_eq!(message.trim(), "feat: a");
        let ran = std::fs::read_to_string(format!("{repo}/.git/ran")).unwrap();
        assert_eq!(ran, "pre\n");
    }
}
