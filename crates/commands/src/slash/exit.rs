use super::Command;
use crate::app::App;

pub struct Exit;

impl Command for Exit {
    fn name(&self) -> &'static str {
        "exit"
    }

    fn description(&self) -> &'static str {
        "end the session and quit"
    }

    fn run(&self, app: &mut App<'_>, _args: &str) -> Result<(), String> {
        app.leaving = true;
        Ok(())
    }
}
