use super::{Always, relayed_path, remember_relayed};
use sdk::ports::Files;
use testkit::Memory;

#[test]
fn a_tool_always_allowed_is_held_for_the_rest_of_the_session() {
    let files = Memory::default();
    let always = Always::default();
    assert!(!always.holds(&files, "Bash"));
    always.remember("Bash");
    always.remember("Bash");
    assert!(always.holds(&files, "Bash"));
    assert!(!always.holds(&files, "Write"));
}

#[test]
fn a_background_agent_holds_what_its_parent_always_allowed_for_it() {
    let files = Memory::default();
    let path = relayed_path("/home", "builder-4-x");
    assert_eq!(path, "/home/agents/always/builder-4-x.json");
    let always = Always::default();
    always.relay(path.clone());
    assert!(!always.holds(&files, "note"));
    remember_relayed(&files, &path, "note").unwrap();
    remember_relayed(&files, &path, "note").unwrap();
    assert_eq!(files.read(&path).unwrap(), r#"["note"]"#);
    assert!(always.holds(&files, "note"));
}
