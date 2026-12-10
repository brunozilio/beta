use super::Command;
use crate::app::App;

pub struct Clear;

impl Command for Clear {
    fn name(&self) -> &'static str {
        "clear"
    }

    fn description(&self) -> &'static str {
        "start a new conversation"
    }

    fn run(&self, app: &mut App<'_>, _args: &str) -> Result<(), String> {
        app.session.clear();
        app.console.clear()?;
        app.menus(&[]);
        app.console.notice("Started a new conversation.")
    }
}
