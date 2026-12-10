use super::Command;
use crate::app::App;
use crate::jobs;
use std::io::Write;

pub struct Tasks;

impl<W: Write + Send> Command<W> for Tasks {
    fn name(&self) -> &'static str {
        "tasks"
    }

    fn description(&self) -> &'static str {
        "show the background commands, read their output or stop them"
    }

    fn run(&self, app: &mut App<'_, W>, _args: &str) -> Result<(), String> {
        jobs::handle(app)
    }
}
