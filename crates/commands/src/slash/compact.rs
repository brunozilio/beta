use super::Command;
use crate::app::App;

pub struct Compact;

impl Command for Compact {
    fn name(&self) -> &'static str {
        "compact"
    }

    fn description(&self) -> &'static str {
        "summarize the older conversation to free the context window: /compact [what to keep]"
    }

    fn run(&self, app: &mut App<'_>, args: &str) -> Result<(), String> {
        app.compact(args)
    }
}
