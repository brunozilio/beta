use super::{brings, trusted, trusting};
use json::Value;
use sdk::ports::Files;
use testkit::Memory;

#[test]
fn a_folder_brings_something_only_with_skills_agents_hooks_or_settings() {
    let files = Memory::default();
    let folders = ["/w".to_string(), "/w/api".to_string()];
    assert!(!brings(&files, &folders));
    files.write("/w/.agents/memory/MEMORY.md", "- a").unwrap();
    files.write("/w/.agents/.gitignore", "*").unwrap();
    assert!(!brings(&files, &folders));
    files
        .write("/w/api/.agents/skills/x/SKILL.md", "---")
        .unwrap();
    assert!(brings(&files, &folders));
}

#[test]
fn a_trusted_folder_covers_the_folders_inside_it_and_trusting_keeps_the_rest() {
    let config =
        json::parse(r#"{"model":"m","trusted_folders":["/home/ana/work"]}"#).unwrap_or(Value::Null);
    assert!(trusted(&config, "/home/ana/work"));
    assert!(trusted(&config, "/home/ana/work/api/"));
    assert!(!trusted(&config, "/home/ana/workshop"));
    assert!(!trusted(&Value::Null, "/w"));
    let more = trusting(&config, "/srv/app/");
    assert!(trusted(&more, "/srv/app"));
    assert!(trusted(&more, "/home/ana/work"));
    assert_eq!(more.get("model").and_then(Value::as_str), Some("m"));
    let again = trusting(&more, "/srv/app");
    assert_eq!(again, more);
    assert!(trusted(&trusting(&Value::Null, "/w"), "/w"));
}
