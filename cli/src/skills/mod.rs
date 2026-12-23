mod author_workflow;
mod browser_tools;
mod commit;
mod computer_tools;
mod consolidate_memory;
mod run_and_check;
mod stop_slop;

use sdk::Skill;

pub fn all() -> Vec<Box<dyn Skill>> {
    vec![
        Box::new(run_and_check::RunAndCheck),
        Box::new(commit::Commit),
        Box::new(browser_tools::BrowserTools),
        Box::new(computer_tools::ComputerTools),
        Box::new(consolidate_memory::ConsolidateMemory),
        Box::new(stop_slop::StopSlop),
        Box::new(author_workflow::AuthorWorkflow),
    ]
}

#[cfg(test)]
mod tests;
