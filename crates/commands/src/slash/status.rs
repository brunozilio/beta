use super::Command;
use crate::app::App;
use crate::views::status;

pub struct Status;

impl Command for Status {
    fn name(&self) -> &'static str {
        "status"
    }

    fn description(&self) -> &'static str {
        "show the model, mode, session and providers"
    }

    fn run(&self, app: &mut App<'_>, _args: &str) -> Result<(), String> {
        status::show(app)
    }
}
