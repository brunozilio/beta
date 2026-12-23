use super::missing;

#[test]
fn a_program_is_missing_only_when_the_shell_itself_says_so_of_one_the_command_runs() {
    let bash = "PNG 1448\nsh: line 1: gh: command not found";
    let dash = "/bin/sh: 1: gh: not found\nok";
    assert_eq!(missing("file a.png; gh pr list | cat", bash), Some("gh"));
    assert_eq!(missing("gh pr list; echo ok", dash), Some("gh"));
    for (command, printed) in [
        ("cat build.log", bash),
        ("grep -rn gh docs", bash),
        ("gh pr list", "gh: command not found"),
        ("gh pr list", "release not found"),
        ("gh pr list", "note: 1: gh: not found"),
    ] {
        assert_eq!(missing(command, printed), None, "{command}: {printed}");
    }
}
