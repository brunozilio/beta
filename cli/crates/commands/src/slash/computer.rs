use super::Command;
use crate::app::App;
use words::tr;

pub struct Computer;

impl Command for Computer {
    fn name(&self) -> &'static str {
        "computer"
    }

    fn description(&self) -> &'static str {
        tr!("how the agent uses your computer")
    }

    fn run(&self, app: &mut App<'_>, _args: &str) -> Result<(), String> {
        app.console.notice(tr!(
            "The agent can see and drive applications on the computer you type from, on macOS or Linux with X11. It asks you, application by application, on your own terminal, and works in the background unless you allow your pointer and keyboard."
        ))
    }
}
