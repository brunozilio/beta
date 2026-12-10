use super::Command;
use crate::app::App;
use crate::views::status;

pub struct Context;

impl Command for Context {
    fn name(&self) -> &'static str {
        "context"
    }

    fn description(&self) -> &'static str {
        "show how full the context window is"
    }

    fn run(&self, app: &mut App<'_>, _args: &str) -> Result<(), String> {
        app.console.notice(&status::context(app).join("\n"))
    }
}
