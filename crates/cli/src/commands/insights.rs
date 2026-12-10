use super::Command;
use super::menu::plain;
use crate::app::App;
use std::io::Write;
use ui::editor::MenuEntry;

pub struct Insights;

impl<W: Write + Send> Command<W> for Insights {
    fn name(&self) -> &'static str {
        "insights"
    }

    fn description(&self) -> &'static str {
        "every few answers, point out something about this session you should know: /insights on or off"
    }

    fn arguments(&self, _app: &App<'_, W>, _models: &[String]) -> Option<Vec<MenuEntry>> {
        Some(plain(&["on", "off"]))
    }

    fn run(&self, app: &mut App<'_, W>, args: &str) -> Result<(), String> {
        let on = match args.trim() {
            "on" => true,
            "off" => false,
            "" => !app.session.insightful(),
            other => {
                return Err(format!(
                    "`{other}` is not on or off; use /insights on or /insights off"
                ));
            }
        };
        app.session.set_insightful(on)?;
        let said = if on {
            "Insights are on: every few answers the model checks for something you should know, and says it only when it matters."
        } else {
            "Insights are off."
        };
        app.screen.brief(said)
    }
}
