use super::Command;
use crate::app::App;
use crate::views::fleet;
use words::tr;

pub struct Background;

impl Command for Background {
    fn name(&self) -> &'static str {
        "background"
    }

    fn description(&self) -> &'static str {
        tr!(
            "move this conversation to the background, with an optional task, and list the sessions"
        )
    }

    fn run(&self, app: &mut App<'_>, args: &str) -> Result<(), String> {
        fleet::background(app, args)
    }
}
