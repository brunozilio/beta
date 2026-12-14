use super::Command;
use crate::app::App;
use crate::views::panel;
use words::tr;

pub struct Recap;

impl Command for Recap {
    fn name(&self) -> &'static str {
        "recap"
    }

    fn description(&self) -> &'static str {
        tr!("say in a sentence or two where this conversation is and what comes next")
    }

    fn run(&self, app: &mut App<'_>, _args: &str) -> Result<(), String> {
        let said = crate::side::recap(&mut app.session)?;
        panel::show(app, tr!("Recap"), &[&said])
    }
}
