use super::{keep, kept, pending, secret};
use std::path::PathBuf;

fn home(name: &str) -> PathBuf {
    let home = std::env::temp_dir().join(format!("cli-kept-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    std::fs::create_dir_all(&home).unwrap();
    home
}

#[test]
fn a_secret_kept_by_the_board_wins_over_the_variable_of_its_name() {
    let home = home("wins");
    let path = std::env::var("PATH").unwrap();
    assert_eq!(secret(&home, "PATH"), Some(path.clone()));
    keep(&home, &vec![("PATH".to_string(), Some("kept".to_string()))]).unwrap();
    assert_eq!(secret(&home, "PATH").as_deref(), Some("kept"));
    let grants = std::fs::read_to_string(home.join("grants.json")).unwrap();
    assert!(grants.contains(r#""server.secrets":{"PATH":"kept"}"#));
    keep(&home, &vec![("PATH".to_string(), None)]).unwrap();
    assert_eq!(kept(&home, "PATH"), None);
    assert_eq!(secret(&home, "PATH"), Some(path));
    let grants = std::fs::read_to_string(home.join("grants.json")).unwrap();
    assert!(!grants.contains("server.secrets"));
    std::fs::remove_dir_all(&home).unwrap();
}

#[test]
fn a_change_not_yet_kept_is_what_a_check_reads() {
    let home = home("pending");
    keep(
        &home,
        &vec![("A_NAME_NEVER_SET".to_string(), Some("old".to_string()))],
    )
    .unwrap();
    let changes = vec![
        ("A_NAME_NEVER_SET".to_string(), None),
        ("ANOTHER_NEVER_SET".to_string(), Some("new".to_string())),
    ];
    assert_eq!(pending(&home, &changes, "A_NAME_NEVER_SET"), None);
    assert_eq!(
        pending(&home, &changes, "ANOTHER_NEVER_SET").as_deref(),
        Some("new")
    );
    assert_eq!(
        pending(&home, &Vec::new(), "A_NAME_NEVER_SET").as_deref(),
        Some("old")
    );
    std::fs::remove_dir_all(&home).unwrap();
}
