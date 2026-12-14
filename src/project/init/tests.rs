use super::*;
use crate::hooks::guardrails::IGNORED;
use crate::project::settings::layers;
use testkit::Memory;

fn at(path: &str) -> String {
    toolbox::brand::fill(&format!("/w/{{folder}}/{path}"))
}

fn relative(path: &str) -> String {
    toolbox::brand::fill(&format!("{{folder}}/{path}"))
}

#[test]
fn a_new_folder_gets_the_ignore_file_and_the_settings_and_no_skill_or_agent() {
    let memory = Memory::default();
    let made = init(&memory, "/w/").unwrap();
    assert_eq!(memory.read(&at(".gitignore")).unwrap(), IGNORED);
    assert_eq!(memory.read(&at("settings.json")).unwrap(), SETTINGS);
    assert!(memory.list(&at("skills")).unwrap_or_default().is_empty());
    assert!(memory.list(&at("agents")).unwrap_or_default().is_empty());
    assert_eq!(made.written.len(), 2);
    assert!(made.kept.is_empty());
}

#[test]
fn running_it_again_changes_nothing_and_keeps_what_the_team_wrote() {
    let memory = Memory::default();
    memory
        .write(&at("settings.json"), "{\"hooks\": []}")
        .unwrap();
    memory.write(&at("skills/spec/SKILL.md"), "ours").unwrap();
    init(&memory, "/w").unwrap();
    let again = init(&memory, "/w").unwrap();
    assert!(again.written.is_empty());
    assert_eq!(again.kept.len(), 2);
    assert_eq!(
        memory.read(&at("settings.json")).unwrap(),
        "{\"hooks\": []}"
    );
    assert_eq!(memory.read(&at("skills/spec/SKILL.md")).unwrap(), "ours");
}

#[test]
fn an_ignore_file_that_exists_is_never_overwritten_even_when_it_hides_everything() {
    let memory = Memory::default();
    memory.write(&at(".gitignore"), "*\n").unwrap();
    let made = init(&memory, "/w").unwrap();
    assert!(made.kept.contains(&relative(".gitignore")));
    assert!(!made.written.contains(&relative(".gitignore")));
    assert_eq!(memory.read(&at(".gitignore")).unwrap(), "*\n");
}

#[test]
fn the_settings_written_are_read_back_without_a_problem() {
    let memory = Memory::default();
    init(&memory, "/w").unwrap();
    let read = layers(&memory, &["/w".to_string()]);
    assert!(read.problems.is_empty(), "{:?}", read.problems);
    assert_eq!(read.found.len(), 1);
}
