use super::*;
use testkit::Memory;
use ui::theme::Level;

fn wanted(pattern: &str) -> Wanted {
    Wanted {
        owner: "brunozilio".into(),
        pattern: pattern.into(),
    }
}

fn cloned(memory: &Memory, pattern: &str) -> (Result<(), String>, String) {
    let ports = Ports {
        shell: memory,
        files: memory,
        folder: "/w",
    };
    let wanted = wanted(pattern);
    let mut out = Vec::new();
    let theme = Theme::new(Level::Plain);
    let result = chosen(&ports, &wanted)
        .and_then(|names| clone_all(&ports, &wanted.owner, &names, (&theme, &mut out)));
    (result, String::from_utf8(out).unwrap())
}

#[test]
fn a_pattern_clones_every_listed_repository_it_matches_in_order() {
    let memory = Memory::default();
    memory.output(0, "big-workflow\nbeta\nbig-ai-providers\nsmall-big\n");
    let (result, said) = cloned(&memory, "big-*");
    assert_eq!(result, Ok(()));
    assert!(said.contains("✓ big-workflow"), "{said}");
    assert!(said.ends_with("✓ cloned 2 of 2 into /w\n"), "{said}");
    assert_eq!(
        memory.commands(),
        [
            "gh repo list brunozilio --limit 1000 --json name --jq '.[].name'",
            "gh repo clone brunozilio/big-ai-providers",
            "gh repo clone brunozilio/big-workflow",
        ]
    );
    assert!(memory.folders().iter().all(|folder| folder == "/w"));
}

#[test]
fn a_name_without_wildcards_is_cloned_without_listing() {
    let memory = Memory::default();
    let (result, _) = cloned(&memory, "beta");
    assert_eq!(result, Ok(()));
    assert_eq!(memory.commands(), ["gh repo clone brunozilio/beta"]);
}

#[test]
fn a_folder_that_exists_is_skipped() {
    let memory = Memory::default();
    memory.write("/w/big-a", "").unwrap();
    memory.output(0, "big-a\nbig-b\n");
    let (result, said) = cloned(&memory, "big-*");
    assert_eq!(result, Ok(()));
    assert!(said.contains("/w/big-a already exists, skipped"));
    assert_eq!(
        memory.commands().last().unwrap(),
        "gh repo clone brunozilio/big-b"
    );
}

#[test]
fn nothing_matching_is_an_error_naming_the_pattern() {
    let memory = Memory::default();
    memory.output(0, "beta\n");
    let (result, _) = cloned(&memory, "big-*");
    assert_eq!(
        result,
        Err("no repository of brunozilio matches big-*".into())
    );
}

#[test]
fn a_failed_listing_says_how_to_sign_in() {
    let memory = Memory::default();
    memory.output(1, "HTTP 401: Bad credentials\n");
    let refused = cloned(&memory, "big-*").0.unwrap_err();
    assert!(refused.contains("Bad credentials"));
    assert!(refused.contains("gh auth login"));
}

#[test]
fn a_failed_clone_carries_on_and_counts_the_failures() {
    let memory = Memory::default();
    memory.output(0, "big-a\nbig-b\n");
    memory.output(128, "Cloning...\nfatal: repository not found\n");
    let (result, said) = cloned(&memory, "big-*");
    assert_eq!(result, Err("1 of 2 repositories failed to clone".into()));
    assert!(said.contains("could not clone big-a: fatal: repository not found"));
    assert_eq!(memory.commands().len(), 3);
}

#[test]
fn listed_lines_that_are_not_names_never_reach_the_shell() {
    let memory = Memory::default();
    memory.output(0, "warning: something\nbig-$(rm -rf ~)\nbig-ok\n");
    let (result, _) = cloned(&memory, "big-*");
    assert_eq!(result, Ok(()));
    assert_eq!(
        memory.commands().last().unwrap(),
        "gh repo clone brunozilio/big-ok"
    );
    assert_eq!(memory.commands().len(), 2);
}
