use super::Command;
use crate::app::App;

pub struct Recap;

impl Command for Recap {
    fn name(&self) -> &'static str {
        "recap"
    }

    fn description(&self) -> &'static str {
        "say in a sentence or two where this conversation is and what comes next"
    }

    fn run(&self, app: &mut App<'_>, _args: &str) -> Result<(), String> {
        let said = app.session.recap()?;
        app.console.notice(&format!("Recap · {said}"))
    }
}
