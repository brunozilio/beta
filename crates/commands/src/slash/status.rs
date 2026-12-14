use super::Command;
use crate::app::App;
use crate::views::status;
use words::tr;

pub struct Status;

impl Command for Status {
    fn name(&self) -> &'static str {
        "status"
    }

    fn description(&self) -> &'static str {
        tr!("show the model, mode, session, usage and context")
    }

    fn run(&self, app: &mut App<'_>, _args: &str) -> Result<(), String> {
        status::show(app, status::STATUS)
    }

    fn glance(&self) -> Option<usize> {
        Some(status::STATUS)
    }
}
