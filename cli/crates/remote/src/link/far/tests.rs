use super::Far;
use std::path::PathBuf;

fn far() -> Far {
    Far {
        home: PathBuf::from("/h/.x"),
        destination: "me@there".into(),
        identity: Some("/k".into()),
        folder: "it's here".into(),
    }
}

#[test]
fn the_folder_reaches_the_other_side_as_one_word() {
    assert!(far().command().contains("'it'\\''s here' \"$SHELL\" -lc '"));
}

#[test]
fn a_reconnection_never_asks_and_shares_the_first_connection() {
    let asking = far().arguments(true);
    assert!(!asking.contains(&"BatchMode=yes".to_string()));
    let quiet = far().arguments(false);
    assert!(quiet.contains(&"BatchMode=yes".to_string()));
    assert!(quiet.contains(&"ControlPath=/h/.x/remote/ssh-%C".to_string()));
    let end = &quiet[quiet.len() - 5..];
    assert_eq!(end[..4], ["-i", "/k", "--", "me@there"]);
}

#[test]
fn a_home_too_deep_for_a_socket_connects_without_sharing() {
    let deep = Far {
        home: PathBuf::from("/a-home-folder/that-is/far-too-deep/for-a-socket"),
        ..far()
    };
    assert!(
        !deep
            .arguments(true)
            .iter()
            .any(|each| each.starts_with("Control"))
    );
}
