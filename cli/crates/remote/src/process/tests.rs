use super::*;
use std::ffi::OsStr;

fn set(command: &Command) -> Vec<(String, Option<String>)> {
    let shown = |value: Option<&OsStr>| value.map(|value| value.to_string_lossy().to_string());
    command
        .get_envs()
        .map(|(name, value)| (name.to_string_lossy().to_string(), shown(value)))
        .collect()
}

fn value_of(command: &Command, name: &str) -> Option<Option<String>> {
    set(command)
        .into_iter()
        .find(|(each, _)| each == name)
        .map(|(_, value)| value)
}

#[test]
fn a_daemon_never_inherits_the_variables_that_tell_a_session_what_to_do() {
    let command = detached(Path::new("/h"), &[DAEMON, RUN]).unwrap();
    for name in own() {
        assert_eq!(value_of(&command, &name), Some(None), "{name}");
    }
    assert_eq!(
        value_of(&command, &home_variable()),
        Some(Some("/h".to_string()))
    );
}

#[test]
fn a_session_started_with_no_carried_environment_holds_only_what_its_own_start_gives() {
    let given = [(resume(), "s-9")];
    let given: Vec<(&str, &str)> = given.iter().map(|(n, v)| (n.as_str(), *v)).collect();
    let command = session_with(Path::new("/h"), "/work", &[], &given).unwrap();
    assert_eq!(value_of(&command, &resume()), Some(Some("s-9".to_string())));
    for name in [ticket(), prompt(), held(), watched()] {
        assert_eq!(value_of(&command, &name), Some(None), "{name}");
    }
}

#[test]
fn a_daemon_started_from_a_person_s_session_is_nobody_s() {
    let mut command = detached(Path::new("/h"), &[DAEMON, RUN]).unwrap();
    impersonal(&mut command);
    for name in [person(), "GH_CONFIG_DIR".to_string()] {
        assert_eq!(value_of(&command, &name), Some(None), "{name}");
    }
}
