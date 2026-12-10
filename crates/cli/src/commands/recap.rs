use super::Command;
use crate::app::App;
use std::io::Write;

pub struct Recap;

impl<W: Write + Send> Command<W> for Recap {
    fn name(&self) -> &'static str {
        "recap"
    }

    fn description(&self) -> &'static str {
        "say in a sentence or two where this conversation is and what comes next"
    }

    fn run(&self, app: &mut App<'_, W>, _args: &str) -> Result<(), String> {
        let said = app.session.recap()?;
        app.screen.notice(&format!("Recap · {said}"))
    }
}
