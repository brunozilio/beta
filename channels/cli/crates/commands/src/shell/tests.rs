use super::run;
use crate::testing::Machine;

#[test]
fn a_shell_command_runs_in_the_root_and_says_how_it_ended() {
    let machine = Machine::default();
    machine.disk.output(3, "boom\n");
    let ran = run(&machine.host(), " make test ").unwrap();
    assert_eq!(ran.shown, "boom\n(exit 3)");
    assert!(!ran.ok);
    assert_eq!(machine.disk.commands(), vec!["make test"]);
}

#[test]
fn an_interrupted_shell_command_keeps_its_output_and_says_it_was_interrupted() {
    let machine = Machine::default();
    machine.disk.output(130, "64 bytes from 8.8.8.8\n");
    machine.screen.cancel();
    let ran = run(&machine.host(), "ping google.com").unwrap();
    assert_eq!(ran.shown, "64 bytes from 8.8.8.8\n(interrupted)");
    assert!(ran.ok);
}

#[test]
fn a_shell_command_shows_what_it_prints_while_it_runs() {
    let machine = Machine::default();
    machine.disk.output(0, "64 bytes from 8.8.8.8\n");
    run(&machine.host(), "ping google.com").unwrap();
    assert_eq!(
        machine.screen.running(),
        vec!["".to_string(), "64 bytes from 8.8.8.8\n".to_string()]
    );
}

#[test]
fn a_shell_command_output_is_kept_as_a_terminal_would_show_it() {
    let machine = Machine::default();
    machine
        .disk
        .output(0, "\u{1b}[32m  0%\r100%\u{1b}[0m\r\ndone\n");
    let ran = run(&machine.host(), "curl google.com").unwrap();
    assert_eq!(ran.shown, "100%\ndone");
    assert!(ran.ok);
}

#[test]
fn an_empty_shell_command_says_what_to_type_and_runs_nothing() {
    let machine = Machine::default();
    let refused = run(&machine.host(), "  ").unwrap_err();
    assert!(refused.contains("!git status"), "{refused}");
    assert!(machine.disk.commands().is_empty());
}
