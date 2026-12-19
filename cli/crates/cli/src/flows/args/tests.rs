use super::*;

fn words(line: &str) -> Vec<String> {
    line.split(' ').map(str::to_string).collect()
}

#[test]
fn other_arguments_are_left_to_the_rest_of_the_program() {
    assert_eq!(asked(&words("-p hello")), Ok(None));
    assert_eq!(asked(&[]), Ok(None));
}

#[test]
fn a_bare_call_or_help_asks_for_help() {
    assert_eq!(asked(&words("workflow")), Ok(Some(Asked::Help)));
    assert_eq!(asked(&words("workflow --help")), Ok(Some(Asked::Help)));
}

#[test]
fn a_run_takes_its_name_input_id_and_folder() {
    let line = r#"workflow run release --input {"v":"1"} --run r-1 --folder /work"#;
    let input = json::parse(r#"{"v":"1"}"#).unwrap();
    assert_eq!(
        asked(&words(line)),
        Ok(Some(Asked::Run {
            name: "release".to_string(),
            input,
            run: Some("r-1".to_string()),
            folder: Some("/work".to_string()),
        }))
    );
}

#[test]
fn a_signal_and_a_cancel_name_their_run() {
    assert_eq!(
        asked(&words("workflow signal r-1 approved --payload true")),
        Ok(Some(Asked::Signal {
            run: "r-1".to_string(),
            name: "approved".to_string(),
            payload: Value::Bool(true),
        }))
    );
    assert_eq!(
        asked(&words("workflow cancel r-1 --reason late")),
        Ok(Some(Asked::Cancel {
            run: "r-1".to_string(),
            reason: "late".to_string(),
        }))
    );
    assert_eq!(
        asked(&words("workflow resume r-1")),
        Ok(Some(Asked::Resume("r-1".to_string())))
    );
}

#[test]
fn a_wrong_call_points_to_the_usage() {
    assert!(asked(&words("workflow run")).is_err());
    assert!(asked(&words("workflow run a b")).is_err());
    assert!(
        asked(&words("workflow run a --input nope"))
            .unwrap_err()
            .contains("takes JSON")
    );
    assert!(asked(&words("workflow list --json")).is_err());
    assert!(asked(&words("workflow fly")).is_err());
    assert!(asked(&words("workflow run a --run x --run y")).is_err());
}
