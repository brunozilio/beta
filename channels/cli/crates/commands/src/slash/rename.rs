use super::Command;
use crate::app::App;
use sys::tr;

pub struct Rename;

impl Command for Rename {
    fn name(&self) -> &'static str {
        "rename"
    }

    fn description(&self) -> &'static str {
        tr!(
            "name this conversation for /resume: /rename <title>, or no title to let the model name it"
        )
    }

    fn run(&self, app: &mut App<'_>, args: &str) -> Result<(), String> {
        let title = match args.trim() {
            "" => crate::side::name(&mut app.session)?,
            given => app.session.set_title(given)?,
        };
        app.console
            .brief(&tr!("This conversation is now named {}.", title))
    }
}
