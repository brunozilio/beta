use super::all;

#[test]
fn every_tool_has_a_unique_name_and_a_description() {
    let tools = all();
    let mut names: Vec<&str> = tools.iter().map(|tool| tool.name()).collect();
    names.sort_unstable();
    names.dedup();
    assert_eq!(names.len(), tools.len());
    assert!(tools.iter().all(|tool| !tool.description().is_empty()));
}

#[test]
fn only_the_tools_that_change_things_are_not_read_only() {
    let writers: Vec<&str> = all()
        .iter()
        .filter(|tool| !tool.read_only())
        .map(|tool| tool.name())
        .collect();
    assert_eq!(
        writers,
        vec![
            "Write",
            "Edit",
            "NotebookEdit",
            "Bash",
            "TaskStop",
            "Present",
            "WebFetch"
        ]
    );
}
