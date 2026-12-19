use super::explain_worktrees;
use sdk::ports::Files;
use testkit::Memory;

#[test]
fn a_worktrees_folder_gets_a_readme_once_and_stays_out_of_git() {
    let files = Memory::default();
    let at = |path: &str| toolbox::brand::fill(&format!("/repo/{{folder}}/{path}"));
    explain_worktrees(&files, "/repo");
    assert!(!files.exists(&at("worktrees/README.md")));
    files.write(&at("worktrees/SIS-1/a.txt"), "x").unwrap();
    explain_worktrees(&files, "/repo/");
    let readme = files.read(&at("worktrees/README.md")).unwrap();
    assert!(readme.contains(&toolbox::brand::fill("`{name} mail --help`")));
    assert!(!readme.contains("{name}") && !readme.contains("{folder}"));
    assert!(files.exists(&at(".gitignore")));
    files.write(&at("worktrees/README.md"), "kept").unwrap();
    explain_worktrees(&files, "/repo");
    assert_eq!(files.read(&at("worktrees/README.md")).unwrap(), "kept");
}
