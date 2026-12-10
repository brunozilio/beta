use super::Command;
use super::menu::plain;
use crate::app::App;
use std::io::Write;
use ui::editor::MenuEntry;

pub struct Suggest;

impl<W: Write + Send> Command<W> for Suggest {
    fn name(&self) -> &'static str {
        "suggest"
    }

    fn description(&self) -> &'static str {
        "suggest the next prompt in the empty box after each answer, tab to use it: /suggest on or off"
    }

    fn arguments(&self, _app: &App<'_, W>, _models: &[String]) -> Option<Vec<MenuEntry>> {
        Some(plain(&["on", "off"]))
    }

    fn run(&self, app: &mut App<'_, W>, args: &str) -> Result<(), String> {
        let on = match args.trim() {
            "on" => true,
            "off" => false,
            "" => !app.session.suggesting(),
            other => {
                return Err(format!(
                    "`{other}` is not on or off; use /suggest on or /suggest off"
                ));
            }
        };
        app.session.set_suggesting(on)?;
        let said = if on {
            "Suggestions are on: after each answer the next prompt may appear in the box; tab uses it."
        } else {
            "Suggestions are off."
        };
        app.screen.brief(said)
    }
}
