use super::{all, base, launched, layers, program, verb};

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

#[test]
fn a_program_started_through_a_wrapper_or_a_prefix_with_options_is_among_those_launched() {
    let names = |text: &str| {
        let words = all(text).remove(0);
        launched(&words)
            .iter()
            .map(|(name, _)| name.to_string())
            .collect::<Vec<_>>()
    };
    assert!(names("env -i curl host").contains(&"curl".to_string()));
    assert!(names("timeout 5 /usr/bin/curl host").contains(&"curl".to_string()));
    assert!(names("xargs -n1 ssh").contains(&"ssh".to_string()));
    assert_eq!(names("echo curl"), ["echo"]);
}
