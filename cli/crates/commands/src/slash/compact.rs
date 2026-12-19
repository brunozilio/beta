use super::Command;
use crate::app::App;
use words::tr;

pub struct Compact;

impl Command for Compact {
    fn name(&self) -> &'static str {
        "compact"
    }

    fn description(&self) -> &'static str {
        tr!("summarize the older conversation to free the context window: /compact [what to keep]")
    }

    fn run(&self, app: &mut App<'_>, args: &str) -> Result<(), String> {
        app.compact(args)
    }
}
