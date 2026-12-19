use super::*;
use testkit::Memory;

fn runner() -> Runner {
    Runner {
        granted: Default::default(),
        program: "/bin/it's".to_string(),
        home: "/home/a".to_string(),
        environment: vec![("PATH".to_string(), "/bin".to_string())],
    }
}

#[test]
fn a_run_starts_the_program_in_the_background_with_every_word_quoted() {
    let shell = Memory::default();
    runner()
        .start(&shell, "/work", &["run", "release", "--input", "{\"a\":1}"])
        .unwrap();
    let ran = shell.commands();
    let home = sys::brand::variable("HOME");
    assert_eq!(
        ran.last().map(String::as_str),
        Some(
            format!(
                "{home}='/home/a' exec '/bin/it'\\''s' workflow 'run' 'release' '--input' '{{\"a\":1}}'"
            )
            .as_str()
        )
    );
}

#[test]
fn a_session_without_the_program_cannot_start_a_run() {
    let shell = Memory::default();
    let none = Runner::default();
    assert!(none.start(&shell, "/work", &["run", "x"]).is_err());
}

#[test]
fn a_job_of_a_run_is_named_by_its_action_and_workflow() {
    let line = runner().line(&["run", "release"]).unwrap();
    assert_eq!(job(&line), Some("run release".to_string()));
    assert_eq!(job("ls -la"), None);
    assert_eq!(fresh_run("release", 5, "ab12"), "release-5-ab12");
}
