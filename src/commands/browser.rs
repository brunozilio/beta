use super::Command;
use crate::app::App;
use crate::browsing;
use std::io::Write;

pub struct Browser;

impl<W: Write + Send> Command<W> for Browser {
    fn name(&self) -> &'static str {
        "browser"
    }

    fn description(&self) -> &'static str {
        "install the Chrome extension and show the connected browsers"
    }

    fn run(&self, app: &mut App<'_, W>, _args: &str) -> Result<(), String> {
        browsing::handle(app)
    }
}
