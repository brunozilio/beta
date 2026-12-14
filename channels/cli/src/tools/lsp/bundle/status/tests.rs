use super::{State, java_major, state};
use crate::tools::lsp::bundle::all;
use testkit::Memory;

fn config(text: &str) -> json::Value {
    json::parse(text).unwrap()
}

#[test]
fn the_java_major_version_is_read_from_old_and_new_version_lines() {
    assert_eq!(
        java_major("openjdk version \"21.0.2\" 2024-01-16"),
        Some(21)
    );
    assert_eq!(java_major("java version \"1.8.0_391\""), Some(8));
    assert_eq!(java_major("openjdk version \"17\" 2021-09-14"), Some(17));
    assert_eq!(
        java_major("The operation couldn't be completed. Unable to locate a Java Runtime."),
        None
    );
}

#[test]
fn java_needs_a_runtime_of_21_or_later_and_says_which_one_it_found() {
    let java = all()[0];
    let shell = Memory::default();
    shell.output(1, "Unable to locate a Java Runtime.");
    assert_eq!(
        state(&java, &config("{}"), "/home", &shell),
        State::Missing("needs Java 21+, found none".to_string())
    );
    shell.output(0, "openjdk version \"17.0.9\" 2023-10-17");
    assert_eq!(
        state(&java, &config("{}"), "/home", &shell),
        State::Missing("needs Java 21+, found 17".to_string())
    );
    shell.output(0, "openjdk version \"21.0.2\" 2024-01-16");
    assert_eq!(
        state(&java, &config("{}"), "/home", &shell),
        State::Available
    );
    assert_eq!(shell.commands()[0], "java -version 2>&1");
}

#[test]
fn an_installed_server_shows_its_version_and_one_set_by_hand_shows_its_program() {
    let (java, python) = (all()[0], all()[1]);
    let shell = Memory::default();
    let ours = config(
        r#"{"lsp":{"java":{"command":"java","args":["-data","/home/lsp/jdtls/data/{workspace_id}","-jar","/home/lsp/jdtls/1.64.0/plugins/l.jar"]},
                       "python":{"command":"pyright-langserver","args":["--stdio"]}}}"#,
    );
    assert_eq!(
        state(&java, &ours, "/home", &shell),
        State::Installed("1.64.0".to_string())
    );
    assert_eq!(
        state(&python, &ours, "/home", &shell),
        State::Configured("pyright-langserver".to_string())
    );
    assert!(shell.commands().is_empty());
}
