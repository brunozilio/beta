use super::Command;
use super::menu::plain;
use crate::app::App;
use std::io::Write;
use ui::editor::MenuEntry;

pub struct Advisor;

impl<W: Write + Send> Command<W> for Advisor {
    fn name(&self) -> &'static str {
        "advisor"
    }

    fn description(&self) -> &'static str {
        "let the agent consult a stronger model that reviews the whole conversation: /advisor on or off"
    }

    fn arguments(&self, _app: &App<'_, W>, _models: &[String]) -> Option<Vec<MenuEntry>> {
        Some(plain(&["on", "off"]))
    }

    fn run(&self, app: &mut App<'_, W>, args: &str) -> Result<(), String> {
        let on = match args.trim() {
            "on" => true,
            "off" => false,
            "" => !app.session.advisor(),
            other => {
                return Err(format!(
                    "`{other}` is not on or off; use /advisor on or /advisor off"
                ));
            }
        };
        app.session.set_advisor(on)?;
        let said = if on {
            "The advisor is on: the agent can consult a stronger model, which reads the whole conversation."
        } else {
            "The advisor is off."
        };
        app.screen.brief(said)
    }
}
