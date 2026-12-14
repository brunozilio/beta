use super::Command;
use crate::app::App;
use words::tr;

pub struct Exit;

impl Command for Exit {
    fn name(&self) -> &'static str {
        "exit"
    }

    fn description(&self) -> &'static str {
        tr!("end the session and quit")
    }

    fn run(&self, app: &mut App<'_>, _args: &str) -> Result<(), String> {
        app.leaving = true;
        Ok(())
    }
}
