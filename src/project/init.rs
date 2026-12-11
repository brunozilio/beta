use super::{Copied, FLOW, copy};
use crate::hooks::guardrails::keep_out_of_git;
use sdk::ports::Files;

pub const SETTINGS: &str = "{\n  \"connectors\": [],\n  \"hooks\": [],\n  \"environment\": [],\n  \"lsp\": {},\n  \"worktree_exceptions\": []\n}\n";

pub fn init(files: &dyn Files, root: &str) -> Result<Copied, String> {
    let root = root.trim_end_matches('/');
    let folder = sys::brand::folder();
    let mut made = Copied::default();
    let ignore = format!("{folder}/.gitignore");
    let full = format!("{root}/{ignore}");
    let before = files.read(&full).ok();
    keep_out_of_git(files, root);
    let after = files.read(&full).ok();
    if after.is_none() {
        return Err(format!(
            "could not write {full}; check that the folder can be written"
        ));
    }
    note(&mut made, ignore, before == after);
    let settings = format!("{folder}/settings.json");
    let full = format!("{root}/{settings}");
    let had = files.exists(&full);
    if !had {
        files.write(&full, SETTINGS)?;
    }
    note(&mut made, settings, had);
    let copied = copy(files, root, &FLOW)?;
    made.written.extend(copied.written);
    made.kept.extend(copied.kept);
    Ok(made)
}

fn note(made: &mut Copied, path: String, kept: bool) {
    match kept {
        true => made.kept.push(path),
        false => made.written.push(path),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hooks::guardrails::IGNORED;
    use crate::project::settings::layers;
    use testkit::Memory;

    fn at(path: &str) -> String {
        sys::brand::fill(&format!("/w/{{folder}}/{path}"))
    }

    fn relative(path: &str) -> String {
        sys::brand::fill(&format!("{{folder}}/{path}"))
    }

    #[test]
    fn a_new_folder_gets_the_ignore_file_the_settings_and_the_flow() {
        let memory = Memory::default();
        let made = init(&memory, "/w/").unwrap();
        assert_eq!(memory.read(&at(".gitignore")).unwrap(), IGNORED);
        assert_eq!(memory.read(&at("settings.json")).unwrap(), SETTINGS);
        assert!(memory.exists(&at("skills/story/SKILL.md")));
        assert!(memory.exists(&at("agents/sre.md")));
        assert_eq!(made.written.len(), FLOW.len() + 2);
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
        assert_eq!(again.kept.len(), FLOW.len() + 2);
        assert_eq!(
            memory.read(&at("settings.json")).unwrap(),
            "{\"hooks\": []}"
        );
        assert_eq!(memory.read(&at("skills/spec/SKILL.md")).unwrap(), "ours");
    }

    #[test]
    fn an_ignore_file_that_hid_everything_is_replaced() {
        let memory = Memory::default();
        memory.write(&at(".gitignore"), "*\n").unwrap();
        let made = init(&memory, "/w").unwrap();
        assert!(made.written.contains(&relative(".gitignore")));
        assert_eq!(memory.read(&at(".gitignore")).unwrap(), IGNORED);
    }

    #[test]
    fn the_settings_written_are_read_back_without_a_problem() {
        let memory = Memory::default();
        init(&memory, "/w").unwrap();
        let read = layers(&memory, &["/w".to_string()]);
        assert!(read.problems.is_empty(), "{:?}", read.problems);
        assert_eq!(read.found.len(), 1);
    }
}
