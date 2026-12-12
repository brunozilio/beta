use super::Command;
use crate::app::App;
use std::sync::atomic::Ordering;
use sys::tr;

const PLAN: &str = "plan";

pub struct Plan;

impl Command for Plan {
    fn name(&self) -> &'static str {
        PLAN
    }

    fn description(&self) -> &'static str {
        tr!("switch to plan mode: /plan, or /plan <task> to start planning it")
    }

    fn run(&self, app: &mut App<'_>, args: &str) -> Result<(), String> {
        let modes = app.session.modes();
        let at = modes
            .iter()
            .position(|(name, _)| *name == PLAN)
            .ok_or_else(|| tr!("this harness has no plan mode"))?;
        app.session.mode().store(at, Ordering::SeqCst);
        app.console.moved(at)?;
        match args.is_empty() {
            true => Ok(()),
            false => app.turn(args, None),
        }
    }
}
