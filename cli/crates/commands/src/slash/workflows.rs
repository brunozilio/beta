use super::Command;
use crate::app::App;
use crate::console::Entry;
use crate::views::workflows;
use words::tr;

pub struct Workflows;

impl Command for Workflows {
    fn name(&self) -> &'static str {
        "workflows"
    }

    fn description(&self) -> &'static str {
        tr!(
            "list the workflows and their runs; <run> shows one, signal <run> <name> and cancel <run> act on it"
        )
    }

    fn arguments(&self, app: &App<'_>, _models: &[String]) -> Option<Vec<Entry>> {
        let runs = workflows::runs(app);
        let entries = runs
            .iter()
            .map(|record| Entry::new(&record.run, &record.said()));
        Some(entries.collect())
    }

    fn run(&self, app: &mut App<'_>, args: &str) -> Result<(), String> {
        workflows::handle(app, args.trim())
    }
}
