pub mod advisor;
pub mod args;
mod ask_user;
mod background;
pub mod bash;
pub mod coauthor;
pub mod code;
pub mod connector;
pub mod cron;
mod edit_file;
pub mod environment;
mod find;
pub mod glob;
mod grep;
mod ignore;
mod judged;
pub mod lsp;
pub mod monitor;
mod notebook;
pub mod present_plan;
mod read_file;
pub(crate) mod reading;
pub(crate) mod renamed;
mod repo_map;
pub mod review;
pub mod run_command;
#[cfg(test)]
pub(crate) mod testing;
mod todo_write;
mod walk;
mod web_fetch;
pub mod web_search;
pub mod workflow;
mod write_file;

use sdk::Tool;

pub use background::state;
pub use reading::reads_only;
pub use repo_map::declared;
pub use repo_map::outline;
pub use walk::{looks_binary, readable, within, workspace_files};

pub fn all() -> Vec<Box<dyn Tool>> {
    vec![
        Box::new(read_file::ReadFile),
        Box::new(write_file::WriteFile),
        Box::new(edit_file::EditFile),
        Box::new(notebook::NotebookEdit),
        Box::new(find::Find),
        Box::new(grep::Grep),
        Box::new(repo_map::RepoMap),
        Box::new(bash::Bash::default()),
        Box::new(background::TaskOutput),
        Box::new(background::TaskStop),
        Box::new(ask_user::AskUser),
        Box::new(todo_write::TodoWrite),
        Box::new(web_fetch::WebFetch),
    ]
}

#[cfg(test)]
pub fn with_configured() -> Vec<Box<dyn Tool>> {
    let mut tools = all();
    let servers = lsp::Servers::new(vec![lsp::testing::entry("java", ".java")]);
    tools.extend(lsp::tools(&servers, false));
    tools.extend(connector::tools(&connector::Shared::new(Vec::new())));
    tools.extend(cron::tools(&cron::Crons::default()));
    tools.push(monitor::pair().0);
    tools.extend(workflow::tools(&Default::default()));
    tools
}

#[cfg(test)]
mod tests;
