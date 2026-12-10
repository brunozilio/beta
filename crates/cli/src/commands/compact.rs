use super::Command;
use crate::app::App;
use std::io::Write;

pub struct Compact;

impl<W: Write + Send> Command<W> for Compact {
    fn name(&self) -> &'static str {
        "compact"
    }

    fn description(&self) -> &'static str {
        "summarize the older conversation to free the context window: /compact [what to keep]"
    }

    fn run(&self, app: &mut App<'_, W>, args: &str) -> Result<(), String> {
        app.compact(args)
    }
}
