use super::counted;
use crate::testing::{Scratch, programs, repository};

#[test]
fn a_diff_counts_added_and_removed_lines_not_its_headers() {
    assert_eq!(
        counted("--- a/x\n+++ b/x\n@@ -1 +1,2 @@\n-a\n+b\n+c\n"),
        (2, 1)
    );
}

#[test]
fn a_push_without_a_github_sign_in_says_who_connects_it_and_where() {
    use std::os::unix::fs::PermissionsExt;
    let root = Scratch::new("unsigned");
    repository(&root.0.join("api"));
    root.write(
        "bin/git-remote-https",
        "#!/bin/sh\necho \"fatal: could not read Username for 'https://github.com': terminal prompts disabled\" >&2\nexit 128\n",
    );
    let helper = root.0.join("bin/git-remote-https");
    std::fs::set_permissions(helper, std::fs::Permissions::from_mode(0o755)).unwrap();
    let programs = programs();
    let path = root.0.join("api");
    let found = programs.run(&["sh", "-c", "echo $PATH"], &path).out;
    let named = format!("{}/bin:{}", root.text(), found.trim());
    let programs = programs.with(vec![
        ("PATH".to_string(), named),
        ("GIT_EXEC_PATH".to_string(), format!("{}/bin", root.text())),
    ]);
    let line = [
        "git",
        "remote",
        "add",
        "origin",
        "https://github.com/a/b.git",
    ];
    programs.run(&line, &path);
    let why = super::push(&programs, &path, "main").unwrap_err();
    assert!(why.contains("not connected"), "{why}");
}
