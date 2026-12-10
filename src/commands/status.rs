use super::Command;
use crate::app::App;
use crate::views::status;
use std::io::Write;

pub struct Status;

impl<W: Write + Send> Command<W> for Status {
    fn name(&self) -> &'static str {
        "status"
    }

    fn description(&self) -> &'static str {
        "show the model, mode, session and providers"
    }

    fn run(&self, app: &mut App<'_, W>, _args: &str) -> Result<(), String> {
        status::show(app)
    }
}
