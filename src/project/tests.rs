use super::{agents, copy, found, gathered, skills};
use sdk::ports::Files;
use testkit::Memory;

fn disk(entries: &[(&str, &str)]) -> Memory {
    let files = Memory::default();
    for (path, text) in entries {
        files.write(path, text).unwrap();
    }
    files
}

#[test]
fn the_skills_and_agents_of_the_workspace_are_read_and_the_broken_ones_named() {
    let files = disk(&[
        (
            &toolbox::brand::fill("/w/{folder}/skills/spec/SKILL.md"),
            "---\ndescription: Ours\n---\nOur spec.",
        ),
        (
            &toolbox::brand::fill("/w/{folder}/skills/spec/template.md"),
            "# Spec",
        ),
        (
            &toolbox::brand::fill("/w/{folder}/skills/notes/SKILL.md"),
            "---\ndescription: Notes\n---\nNote.",
        ),
        (
            &toolbox::brand::fill("/w/{folder}/skills/broken/SKILL.md"),
            "no fences",
        ),
        (
            &toolbox::brand::fill("/w/{folder}/agents/checker.md"),
            "---\ndescription: Checks\n---\nCheck.",
        ),
        (
            &toolbox::brand::fill("/w/{folder}/agents/readme.txt"),
            "not an agent",
        ),
    ]);
    let found = found(&files, "/w/");
    let names: Vec<&str> = found.skills.iter().map(|each| each.name()).collect();
    assert_eq!(names, ["notes", "spec"]);
    assert!(
        found.skills[1]
            .instructions()
            .contains(&toolbox::brand::fill("/w/{folder}/skills/spec"))
    );
    assert!(
        !found.skills[0]
            .instructions()
            .contains(&toolbox::brand::fill("/w/{folder}/skills/notes"))
    );
    assert_eq!(found.agents.len(), 1);
    assert_eq!(found.problems.len(), 1);
    assert!(found.problems[0].starts_with(&toolbox::brand::fill(
        "skipped /w/{folder}/skills/broken/SKILL.md: "
    )));
}

#[test]
fn a_skill_written_to_the_open_format_with_every_optional_field_is_read() {
    let files = disk(&[
        (
            "/w/.agents/skills/pdf-forms/SKILL.md",
            "---\nname: pdf-forms\ndescription: Fill PDF forms. Use when: a form is given.\nlicense: Apache-2.0\ncompatibility: Needs python3 and network access\nmetadata:\n  author: example-org\n  version: \"1.0\"\nallowed-tools: Bash(python3:*) Read\n---\nRun scripts/fill.py.",
        ),
        ("/w/.agents/skills/pdf-forms/scripts/fill.py", "print()"),
    ]);
    let found = found(&files, "/w");
    assert!(found.problems.is_empty(), "{:?}", found.problems);
    assert_eq!(found.skills[0].name(), "pdf-forms");
    assert_eq!(
        found.skills[0].description(),
        "Fill PDF forms. Use when: a form is given."
    );
    assert!(
        found.skills[0]
            .instructions()
            .contains("folder is /w/.agents/skills/pdf-forms")
    );
}

#[test]
fn a_folder_without_a_skill_file_is_no_skill_and_no_problem() {
    let files = disk(&[("/w/.agents/skills/notes/readme.md", "# Notes")]);
    let found = found(&files, "/w");
    assert!(found.skills.is_empty() && found.problems.is_empty());
}

#[test]
fn the_person_s_own_skills_come_from_home_and_a_repository_wins_on_a_name() {
    let files = disk(&[
        (
            "/home/ana/.agents/skills/notes/SKILL.md",
            "---\ndescription: Mine\n---\nMine.",
        ),
        (
            "/home/ana/.agents/skills/digest/SKILL.md",
            "---\ndescription: Digest\n---\nDigest.",
        ),
        (
            "/home/ana/.agents/agents/helper.md",
            "---\ndescription: Helps\n---\nHelp.",
        ),
        (
            "/w/.agents/skills/notes/SKILL.md",
            "---\ndescription: Team\n---\nTeam.",
        ),
    ]);
    let all = gathered(&files, &["/w".to_string()], "/home/ana/");
    let read: Vec<(&str, &str)> = all
        .skills
        .iter()
        .map(|each| (each.name(), each.instructions()))
        .collect();
    assert_eq!(read, [("digest", "Digest."), ("notes", "Team.")]);
    assert!(all.agents.is_empty());
    let none = gathered(&files, &["/w".to_string()], "");
    assert_eq!(none.skills.len(), 1);
}

#[test]
fn a_workspace_without_a_harness_folder_brings_nothing() {
    let found = found(&Memory::default(), "/w");
    assert!(found.skills.is_empty() && found.agents.is_empty() && found.problems.is_empty());
}

#[test]
fn the_workspace_replaces_a_built_in_by_name_and_adds_the_rest() {
    let files = disk(&[
        (
            &toolbox::brand::fill("/w/{folder}/skills/commit/SKILL.md"),
            "---\ndescription: Ours\n---\nOur commit.",
        ),
        (
            &toolbox::brand::fill("/w/{folder}/skills/notes/SKILL.md"),
            "---\ndescription: Notes\n---\nNote.",
        ),
        (
            &toolbox::brand::fill("/w/{folder}/agents/main.md"),
            "---\ndescription: Ours\n---\nLead.",
        ),
    ]);
    let found = found(&files, "/w");
    let built = crate::skills::all();
    let at = built.iter().position(|each| each.name() == "commit");
    let merged = skills(built, found.skills);
    let commit = merged.iter().position(|each| each.name() == "commit");
    assert_eq!(commit, at);
    assert_eq!(
        merged[commit.unwrap_or_default()].instructions(),
        "Our commit."
    );
    assert_eq!(merged.last().map(|each| each.name()), Some("notes"));
    let merged = agents(crate::agents::all(), found.agents);
    assert_eq!(merged[0].instructions(), "Lead.");
    assert_eq!(merged.len(), crate::agents::all().len());
}

#[test]
fn copying_writes_each_file_once_and_reads_back_as_the_built_in() {
    let files = disk(&[(
        &toolbox::brand::fill("/w/{folder}/skills/commit/SKILL.md"),
        "---\ndescription: Ours\n---\nOur commit.",
    )]);
    let names = ["commit", "run-and-check", "explore", "nothing"];
    let copied = copy(&files, "/w", &names).unwrap();
    assert_eq!(
        copied.written,
        [
            toolbox::brand::fill("{folder}/skills/run-and-check/SKILL.md"),
            toolbox::brand::fill("{folder}/agents/explore.md"),
        ]
    );
    assert_eq!(
        copied.kept,
        [toolbox::brand::fill("{folder}/skills/commit/SKILL.md")]
    );
    assert_eq!(copied.unknown, ["nothing"]);
    let again = copy(&files, "/w", &["explore"]).unwrap();
    assert_eq!(
        again.kept,
        [toolbox::brand::fill("{folder}/agents/explore.md")]
    );
    let found = found(&files, "/w");
    assert!(found.problems.is_empty(), "{:?}", found.problems);
    assert_eq!(found.skills.len() + found.agents.len(), 3);
    let checked = found
        .skills
        .iter()
        .find(|each| each.name() == "run-and-check");
    let built = crate::skills::all();
    let original = built.iter().find(|each| each.name() == "run-and-check");
    assert_eq!(
        checked.map(|each| each.instructions()),
        original.map(|each| each.instructions().trim())
    );
}
