use super::*;

fn text() -> &'static str {
    Init.instructions()
}

#[test]
fn the_rules_file_tells_agents_of_other_tools_how_to_reach_a_session() {
    assert!(text().contains(&toolbox::brand::fill("`{name} mail --help`")));
    assert!(text().contains(&toolbox::brand::fill("under `{folder}/worktrees/`")));
}

#[test]
fn it_starts_from_the_service_map_and_hands_the_rest_of_the_reading_to_explore() {
    let at = |needle: &str| text().find(needle).unwrap_or(usize::MAX);
    assert!(
        at("Call ServiceMap once for the whole folder, before anything else")
            < at("Read what the map cannot give")
    );
    assert!(text().contains("hand this reading to the explore agent with the agent tool"));
    assert!(text().contains("never to Bash, REPL or a run of Read calls"));
    assert!(text().contains("one per picked repository in the same reply"));
}

#[test]
fn it_writes_one_file_per_repository_with_only_the_sections_it_needs() {
    assert!(text().contains("one `AGENTS.md` at its root"));
    assert!(text().contains("Write a section only when the repository has something for it"));
    assert!(text().contains("Never copy the lists of routes or topics"));
    assert!(
        text().contains("write nothing in the folder that is no repository")
            || text().contains("Write nothing in the folder that is no repository")
    );
}

#[test]
fn it_asks_then_presents_the_file_and_the_hooks_before_any_worktree() {
    let at = |needle: &str| text().find(needle).unwrap_or(usize::MAX);
    assert!(
        at("Plan with the person before you draft") < at("present the whole draft with Present")
    );
    assert!(at("present the whole draft with Present") < at("git worktree add"));
    assert!(text().contains(&toolbox::brand::fill("{folder}/worktrees/init")));
    assert!(text().contains("Never merge"));
}

#[test]
fn the_map_gives_the_setup_and_explorers_only_what_it_cannot() {
    assert!(text().contains("call ServiceMap with `repository` for each of them"));
    assert!(text().contains("never list folders, read git or look for files with Bash or REPL"));
    assert!(
        text().contains("Paste that repository's setup and commands from the map into its brief")
    );
    assert!(text().contains("the map wins"));
    assert!(text().contains("A command neither the map nor the explorer found is not written"));
    assert!(text().contains("always read it"));
    assert!(text().contains("even when the repository looks small"));
    assert!(text().contains("in one language from the first line to the last"));
    assert!(text().contains("never adding a remote yourself"));
}

#[test]
fn every_file_is_checked_for_facts_left_to_fill_before_it_is_presented() {
    let at = |needle: &str| text().find(needle).unwrap_or(usize::MAX);
    assert!(at("Check before you present") < at("present the whole draft with Present"));
    assert!(text().contains("never a fact left to fill"));
    assert!(text().contains("would read the same in any repository"));
    assert!(!text().contains("specs/<service>.md"));
}

#[test]
fn each_file_is_its_own_tab_written_whole() {
    assert!(text().contains("one document per file"));
    assert!(text().contains("every repository of the folder in the same call"));
    assert!(text().contains("never point to another tab"));
}

#[test]
fn every_open_question_is_asked_in_the_session_never_left_in_the_file() {
    assert!(!text().contains("Ask the team"));
    assert!(text().contains("asked now, with AskUserQuestion, in this session"));
    assert!(text().contains("never holds a question, a placeholder or a note"));
}

#[test]
fn it_proposes_the_format_lint_and_test_setup_a_repository_lacks() {
    let at = |needle: &str| text().find(needle).unwrap_or(usize::MAX);
    assert!(text().contains("the setup each repository lacks"));
    for tool in [
        "rustfmt",
        "golangci-lint",
        "Spotless",
        "ktlint",
        "ESLint",
        "Ruff",
        "xUnit",
    ] {
        assert!(text().contains(tool), "{tool}");
    }
    assert!(at("Draft the setup the person chose") < at("Draft the hooks"));
    assert!(text().contains("`build: set up <tool>`"));
}

#[test]
fn it_writes_hooks_that_run_the_repository_s_own_checks() {
    assert!(text().contains("`.githooks/pre-commit` and `.githooks/pre-push`"));
    assert!(
        text().contains("When the repository already has a hook manager, add the checks there")
    );
    assert!(text().contains("run each hook once in the worktree"));
    assert!(text().contains("`git config core.hooksPath .githooks`"));
}

#[test]
fn run_again_it_keeps_the_file_and_the_hooks_current() {
    assert!(text().contains("present only the changes, as a diff"));
}
