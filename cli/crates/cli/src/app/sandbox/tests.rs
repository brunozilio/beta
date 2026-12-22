use super::{IMAGE, contains, of, on, runs, served, settings};
use json::Value;

fn read(text: &str) -> Value {
    json::parse(text).unwrap()
}

#[test]
fn it_is_off_until_the_person_s_own_settings_turn_it_on() {
    for off in ["{}", r#"{"sandbox":"off"}"#, r#"{"sandbox":null}"#] {
        assert!(!on(&read(off)), "{off}");
        assert!(
            of(&read(off), ("/work", "/home/me/.kept"), &[])
                .unwrap()
                .is_none()
        );
    }
    assert!(on(&read(r#"{"sandbox":"docker"}"#)));
    assert!(on(&read(r#"{"sandbox":{"network":"off"}}"#)));
}

#[test]
fn a_server_turns_it_on_unless_someone_already_chose() {
    let given = served(&read(r#"{"model":"m"}"#)).unwrap();
    assert_eq!(given.to_json(), r#"{"model":"m","sandbox":"docker"}"#);
    assert!(served(&Value::Null).is_some());
    assert!(served(&read(r#"{"sandbox":"off"}"#)).is_none());
}

#[test]
fn only_the_variables_asked_for_and_git_s_own_hooks_go_in() {
    let given = read(
        r#"{"runtime":"podman","network":"off","environment":["CI"],"mounts":["/cache"],"memory":"2g"}"#,
    );
    let variables = [
        ("CI", "1"),
        ("AWS_PROFILE", "prod"),
        ("GIT_CONFIG_VALUE_0", "/home/me/hooks"),
        ("GIT_CONFIG_COUNT", "1"),
    ]
    .map(|(name, value)| (name.to_string(), value.to_string()));
    let found = settings(&given, &variables).unwrap();
    let names: Vec<&str> = found
        .variables
        .iter()
        .map(|(name, _)| name.as_str())
        .collect();
    assert_eq!(names, ["CI", "GIT_CONFIG_VALUE_0", "GIT_CONFIG_COUNT"]);
    assert_eq!(found.mounts, ["/cache", "/home/me/hooks"]);
    assert_eq!((found.image.as_str(), found.network), (IMAGE, false));
    assert_eq!(
        (found.runtime.as_str(), found.memory.as_str()),
        ("podman", "2g")
    );
}

#[test]
fn a_setting_that_makes_no_sense_stops_the_session_instead_of_running_without_it() {
    for wrong in [
        r#"{"sandbox":"dokcer"}"#,
        r#"{"sandbox":{"network":"maybe"}}"#,
        r#"{"sandbox":{"mounts":"/a"}}"#,
        r#"{"sandbox":{"runtime":"sh"}}"#,
    ] {
        assert!(
            of(&read(wrong), ("/work", "/home/me/.kept"), &[]).is_err(),
            "{wrong}"
        );
    }
}

#[test]
fn commands_run_without_asking_unless_the_server_s_settings_say_ask() {
    assert!(runs(None) && runs(Some(&read("{}"))));
    assert!(runs(Some(&read(r#"{"sandbox_commands":"run"}"#))));
    for asked in [r#""ask""#, r#""off""#, "false", "{}"] {
        let given = read(&format!(r#"{{"sandbox_commands":{asked}}}"#));
        assert!(!runs(Some(&given)), "{asked}");
    }
}

#[test]
fn a_session_the_board_did_not_start_is_never_taken_for_a_task() {
    let given = of(
        &read(r#"{"sandbox":"docker"}"#),
        ("/work", "/home/me/.kept"),
        &[],
    );
    let sandbox = given.unwrap().unwrap();
    assert!(!sandbox.holds_task());
    assert!(!contains(None, Some(&sandbox)) && !contains(None, None));
}
