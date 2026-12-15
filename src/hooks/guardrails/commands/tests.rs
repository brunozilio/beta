use super::{all, base, layers, program, verb};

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

#[test]
fn the_program_of_a_command_is_found_past_assignments_and_prefixes() {
    let words = |text: &str| all(text).remove(0);
    let run = words("X=1 sudo /bin/rm -rf a");
    let (name, rest) = program(&run).unwrap();
    assert_eq!((name, rest.len()), ("rm", 2));
    assert!(program(&words("X=1")).is_none());
    let git = words("git -C sub --no-pager log -3");
    assert_eq!(verb(&git[1..]), Some("log"));
}

#[test]
fn a_command_is_layered_with_every_script_it_hands_to_a_shell() {
    assert_eq!(layers("ls a"), ["ls a"]);
    assert_eq!(
        layers("sh -c \"bash -c 'echo x > f'\"; eval cat g"),
        [
            "sh -c \"bash -c 'echo x > f'\"; eval cat g",
            "bash -c 'echo x > f'",
            "cat g",
            "echo x > f"
        ]
    );
}
