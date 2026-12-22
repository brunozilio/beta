use super::Command;
use crate::app::App;
use words::tr;

const PLAN: &str = "plan";

pub struct Plan;

impl Command for Plan {
    fn name(&self) -> &'static str {
        PLAN
    }

    fn description(&self) -> &'static str {
        tr!("switch to plan mode")
    }

    fn run(&self, app: &mut App<'_>, args: &str) -> Result<(), String> {
        let at = builtin::modes::named(PLAN).map_err(|_| tr!("this harness has no plan mode"))?;
        app.mode.set(at);
        app.console.moved(at)?;
        match args.is_empty() {
            true => Ok(()),
            false => app.turn(args, None),
        }
    }
}
