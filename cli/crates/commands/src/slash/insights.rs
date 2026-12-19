use super::Command;
use super::menu::plain;
use crate::app::App;
use crate::console::Entry;
use words::tr;

pub struct Insights;

impl Command for Insights {
    fn name(&self) -> &'static str {
        "insights"
    }

    fn description(&self) -> &'static str {
        tr!(
            "every few answers, point out something about this session you should know: /insights on or off"
        )
    }

    fn arguments(&self, _app: &App<'_>, _models: &[String]) -> Option<Vec<Entry>> {
        Some(plain(&["on", "off"]))
    }

    fn run(&self, app: &mut App<'_>, args: &str) -> Result<(), String> {
        let on = match args.trim() {
            "on" => true,
            "off" => false,
            "" => !crate::switches::on(&app.session, crate::switches::INSIGHTS),
            other => {
                return Err(tr!(
                    "`{}` is not on or off; use /insights on or /insights off",
                    other
                ));
            }
        };
        crate::switches::set(&mut app.session, crate::switches::INSIGHTS, on)?;
        let said = if on {
            tr!(
                "Insights are on: every few answers the model checks for something you should know, and says it only when it matters."
            )
        } else {
            tr!("Insights are off.")
        };
        app.console.brief(said)
    }
}
