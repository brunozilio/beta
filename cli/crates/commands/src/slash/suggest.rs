use super::Command;
use super::menu::plain;
use crate::app::App;
use crate::console::Entry;
use words::tr;

pub struct Suggest;

impl Command for Suggest {
    fn name(&self) -> &'static str {
        "suggest"
    }

    fn description(&self) -> &'static str {
        tr!(
            "suggest the next prompt in the empty box after each answer, tab to use it: /suggest on or off"
        )
    }

    fn arguments(&self, _app: &App<'_>, _models: &[String]) -> Option<Vec<Entry>> {
        Some(plain(&["on", "off"]))
    }

    fn run(&self, app: &mut App<'_>, args: &str) -> Result<(), String> {
        let on = match args.trim() {
            "on" => true,
            "off" => false,
            "" => !crate::switches::on(&app.session, crate::switches::SUGGEST),
            other => {
                return Err(tr!(
                    "`{}` is not on or off; use /suggest on or /suggest off",
                    other
                ));
            }
        };
        crate::switches::set(&mut app.session, crate::switches::SUGGEST, on)?;
        let said = if on {
            tr!(
                "Suggestions are on: after each answer the next prompt may appear in the box; tab uses it."
            )
        } else {
            tr!("Suggestions are off.")
        };
        app.console.brief(said)
    }
}
