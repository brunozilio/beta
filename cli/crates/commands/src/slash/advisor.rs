use super::Command;
use super::menu::plain;
use crate::app::App;
use crate::console::Entry;
use builtin::tools::advisor::{ADVISOR_KEY, chosen};
use words::tr;

pub struct Advisor;

impl Command for Advisor {
    fn name(&self) -> &'static str {
        "advisor"
    }

    fn description(&self) -> &'static str {
        tr!(
            "let the agent consult a stronger model that reviews the whole conversation: /advisor on or off"
        )
    }

    fn arguments(&self, _app: &App<'_>, _models: &[String]) -> Option<Vec<Entry>> {
        Some(plain(&["on", "off"]))
    }

    fn run(&self, app: &mut App<'_>, args: &str) -> Result<(), String> {
        let on = match args.trim() {
            "on" => true,
            "off" => false,
            "" => !chosen(app.session.section(ADVISOR_KEY)),
            other => {
                return Err(tr!(
                    "`{}` is not on or off; use /advisor on or /advisor off",
                    other
                ));
            }
        };
        app.session
            .set_section(ADVISOR_KEY, Some(json::Value::Bool(on)))?;
        let said = if on {
            tr!(
                "The advisor is on: the agent can consult a stronger model, which reads the whole conversation."
            )
        } else {
            tr!("The advisor is off.")
        };
        app.console.brief(said)
    }
}
