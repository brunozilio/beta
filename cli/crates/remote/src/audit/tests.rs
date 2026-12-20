use super::{By, note, path, waiting};

#[test]
fn each_act_is_one_line_that_nothing_in_it_can_break() {
    let home = std::env::temp_dir().join(format!("remote-audit-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    note(
        &home,
        ("sso:1", "ana\n{}"),
        "start",
        &[("workspace", "/w"), ("session", "")],
    );
    note(&home, ("owner", "owner"), "end", &[("session", "s1")]);
    let text = std::fs::read_to_string(path(&home)).unwrap();
    let lines: Vec<json::Value> = text
        .lines()
        .map(|line| json::parse(line).unwrap())
        .collect();
    assert_eq!(lines.len(), 2);
    assert_eq!(lines[0].get("name").unwrap().as_str(), Some("ana\n{}"));
    assert_eq!(lines[0].get("workspace").unwrap().as_str(), Some("/w"));
    assert!(lines[0].get("session").is_none());
    assert_eq!(lines[1].get("did").unwrap().as_str(), Some("end"));
}

#[test]
fn whoever_acts_crosses_the_wire_whole_and_a_stranger_does_not() {
    let owner = By::owner("terminal");
    assert_eq!(By::read(&owner.value()), Some(owner));
    for wrong in [
        "{}",
        r#"{"id":"ana","name":"ana","role":"king","via":"web"}"#,
        r#"{"id":"ana","name":"ana","role":"admin","via":"radio"}"#,
        r#"{"id":"","name":"ana","role":"admin","via":"web"}"#,
    ] {
        assert_eq!(By::read(&json::parse(wrong).unwrap()), None, "{wrong}");
    }
}

#[test]
fn a_line_that_could_not_be_written_waits_and_goes_before_the_next_one() {
    let home = std::env::temp_dir().join(format!("remote-audit-left-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    std::fs::create_dir_all(path(&home)).unwrap();
    note(&home, ("owner", "owner"), "first", &[]);
    note(&home, ("owner", "owner"), "second", &[]);
    assert_eq!(waiting(&home), 2);
    std::fs::remove_dir(path(&home)).unwrap();
    note(&home, ("owner", "owner"), "third", &[]);
    assert_eq!(waiting(&home), 0);
    let text = std::fs::read_to_string(path(&home)).unwrap();
    let did = |line: &str| json::parse(line).unwrap().get("did").cloned().unwrap();
    let all: Vec<String> = text.lines().map(|line| did(line).to_json()).collect();
    assert_eq!(all, [r#""first""#, r#""second""#, r#""third""#]);
    let told = std::fs::read_to_string(crate::journal::path(&home)).unwrap();
    assert_eq!(told.matches("the audit is not being written").count(), 1);
    let _ = std::fs::remove_dir_all(&home);
}
