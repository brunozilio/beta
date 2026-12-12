mod args;
mod ask_user;
mod background;
pub mod bash;
pub mod coauthor;
pub mod code;
pub mod connector;
mod edit_file;
pub mod environment;
mod find;
pub mod glob;
mod grep;
mod ignore;
pub mod lsp;
pub mod monitor;
mod notebook;
mod present;
mod present_plan;
mod read_file;
mod reading;
mod repo_map;
pub mod run_command;
mod service_map;
mod todo_write;
mod walk;
mod write_file;

use sdk::Tool;

pub use background::state;
pub use repo_map::declared;
pub use walk::workspace_files;

pub fn all() -> Vec<Box<dyn Tool>> {
    vec![
        Box::new(read_file::ReadFile),
        Box::new(write_file::WriteFile),
        Box::new(edit_file::EditFile),
        Box::new(notebook::NotebookEdit),
        Box::new(find::Find),
        Box::new(grep::Grep),
        Box::new(repo_map::RepoMap),
        Box::new(service_map::ServiceMap),
        Box::new(bash::Bash::default()),
        Box::new(background::TaskOutput),
        Box::new(background::TaskStop),
        Box::new(ask_user::AskUser),
        Box::new(present_plan::PresentPlan),
        Box::new(present::Present),
        Box::new(todo_write::TodoWrite),
    ]
}

#[cfg(test)]
pub fn with_configured() -> Vec<Box<dyn Tool>> {
    let mut tools = all();
    let servers = lsp::Servers::new(vec![lsp::testing::entry("java", ".java")]);
    tools.extend(lsp::tools(&servers, false));
    tools.extend(connector::tools(&connector::Shared::new(Vec::new())));
    tools
}

#[cfg(test)]
mod tests {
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
                "Present"
            ]
        );
    }
}
