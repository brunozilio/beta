use super::Command;
use crate::app::App;
use std::io::Write;

pub struct Exit;

impl<W: Write + Send> Command<W> for Exit {
    fn name(&self) -> &'static str {
        "exit"
    }

    fn description(&self) -> &'static str {
        "end the session and quit"
    }

    fn run(&self, app: &mut App<'_, W>, _args: &str) -> Result<(), String> {
        app.leaving = true;
        Ok(())
    }
}
