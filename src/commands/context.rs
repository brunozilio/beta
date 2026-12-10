use super::Command;
use crate::app::App;
use crate::views::status;
use std::io::Write;

pub struct Context;

impl<W: Write + Send> Command<W> for Context {
    fn name(&self) -> &'static str {
        "context"
    }

    fn description(&self) -> &'static str {
        "show how full the context window is"
    }

    fn run(&self, app: &mut App<'_, W>, _args: &str) -> Result<(), String> {
        app.screen.notice(&status::context(app).join("\n"))
    }
}
