use super::renamed;

#[test]
fn an_old_tool_name_reads_as_the_new_one_and_any_other_name_stays() {
    assert_eq!(renamed("read_file"), "Read");
    assert_eq!(renamed("bash_background"), "Bash");
    assert_eq!(renamed("list_files"), "Glob");
    assert_eq!(renamed("present_plan"), "ExitPlanMode");
    for (old, new) in super::RENAMED {
        assert_ne!(old, new, "{old} maps to itself");
    }
    assert_eq!(renamed("code_nav"), "LSP");
    assert_eq!(renamed("Read"), "Read");
    assert_eq!(renamed("mcp__jira__search"), "mcp__jira__search");
}
