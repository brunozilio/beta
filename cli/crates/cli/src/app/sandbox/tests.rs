use super::{IMAGE, contains, of, on, runs, served, settings};
use json::Value;
use local::sandbox::network::{self, Network};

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
fn only_the_variables_asked_for_the_lighter_build_and_git_s_own_hooks_go_in() {
    let given = read(
        r#"{"runtime":"podman","network":"off","environment":["CI"],"mounts":["/cache"],"memory":"2g"}"#,
    );
    let variables = [
        ("CI", "1"),
        ("AWS_PROFILE", "prod"),
        ("CARGO_PROFILE_DEV_DEBUG", "1"),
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
    assert_eq!(
        names,
        [
            "CI",
            "CARGO_PROFILE_DEV_DEBUG",
            "GIT_CONFIG_VALUE_0",
            "GIT_CONFIG_COUNT"
        ]
    );
    assert_eq!(found.mounts, ["/cache", "/home/me/hooks"]);
    assert_eq!((found.image.as_str(), found.network), (IMAGE, Network::Off));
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

#[test]
fn the_network_is_the_sandboxes_own_unless_the_settings_go_back_to_the_shared_one() {
    let network = |given: &str| settings(&read(given), &[]).map(|found| found.network);
    assert_eq!(network(r#""docker""#), Ok(Network::Own));
    assert_eq!(network(r#"{"network":"on"}"#), Ok(Network::Own));
    assert_eq!(network(r#"{"network":"shared"}"#), Ok(Network::Shared));
    assert_eq!(network(r#"{"network":"off"}"#), Ok(Network::Off));
}

#[test]
fn the_installer_names_the_network_and_its_bridge_as_the_program_does() {
    let script = crate::installer::script();
    let brand = sys::brand::name();
    let short: String = brand.chars().take(12).collect();
    assert!(script.contains("bridge=\"sb-$(printf '%.12s' \"$name\")\""));
    assert_eq!(network::bridge(), format!("sb-{short}"));
    assert!(script.contains("network=\"$name-sandbox\""));
    assert_eq!(network::name(), format!("{brand}-sandbox"));
}
