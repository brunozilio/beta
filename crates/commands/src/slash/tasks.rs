use super::Command;
use crate::app::App;
use crate::views::tasks;

pub struct Tasks;

impl Command for Tasks {
    fn name(&self) -> &'static str {
        "tasks"
    }

    fn description(&self) -> &'static str {
        "show the background commands, read their output or stop them"
    }

    fn run(&self, app: &mut App<'_>, _args: &str) -> Result<(), String> {
        tasks::handle(app)
    }
}
