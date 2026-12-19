use super::Command;
use crate::app::App;
use crate::views::browser;
use words::tr;

pub struct Browser;

impl Command for Browser {
    fn name(&self) -> &'static str {
        "browser"
    }

    fn description(&self) -> &'static str {
        tr!("install the Chrome extension and show the connected browsers")
    }

    fn run(&self, app: &mut App<'_>, _args: &str) -> Result<(), String> {
        browser::handle(app)
    }
}
