use super::{all, base};

#[test]
fn every_simple_command_is_listed_with_the_ones_a_shell_is_handed_as_text() {
    assert_eq!(
        all("cd w && sh -c 'git add -A; git commit -n' > out.log"),
        [
            vec!["cd", "w"],
            vec!["sh", "-c", "git add -A; git commit -n"],
            vec!["git", "add", "-A"],
            vec!["git", "commit", "-n"],
        ]
    );
    assert_eq!(
        all("eval git push \"--no-verify\"")[1],
        ["git", "push", "--no-verify"]
    );
    assert_eq!(all("bash -lc \"bash -c 'ls a'\"").len(), 3);
    assert_eq!(base("/usr/bin/git"), "git");
}
