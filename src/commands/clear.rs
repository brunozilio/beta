use super::Command;
use crate::app::App;
use crate::screen::lock;
use std::io::Write;

pub struct Clear;

impl<W: Write + Send> Command<W> for Clear {
    fn name(&self) -> &'static str {
        "clear"
    }

    fn description(&self) -> &'static str {
        "start a new conversation"
    }

    fn run(&self, app: &mut App<'_, W>, _args: &str) -> Result<(), String> {
        app.session.clear();
        lock(&app.ui).clear()?;
        app.menus(&[]);
        app.screen.notice("Started a new conversation.")
    }
}
