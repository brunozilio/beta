use super::{brings, trusted};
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
fn a_trusted_folder_covers_what_is_under_it_and_nothing_beside_it() {
    let config = json::parse(r#"{"trusted_folders":["/srv/app/"]}"#).unwrap();
    assert!(trusted(&config, "/srv/app") && trusted(&config, "/srv/app/api"));
    assert!(!trusted(&config, "/srv/application") && !trusted(&config, "/srv"));
    assert!(!trusted(&Value::Null, "/srv/app"));
}
