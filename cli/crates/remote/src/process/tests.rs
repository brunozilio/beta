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
fn a_daemon_never_inherits_who_started_the_program() {
    let command = detached(Path::new("/h"), &[DAEMON, RUN]).unwrap();
    assert_eq!(value_of(&command, &within()), Some(None));
    assert_eq!(
        value_of(&command, &home_variable()),
        Some(Some("/h".to_string()))
    );
}

#[test]
fn a_daemon_started_from_a_person_s_session_is_nobody_s() {
    let mut command = detached(Path::new("/h"), &[DAEMON, RUN]).unwrap();
    impersonal(&mut command);
    for name in [person(), "GH_CONFIG_DIR".to_string()] {
        assert_eq!(value_of(&command, &name), Some(None), "{name}");
    }
}
