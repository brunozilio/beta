use super::Command;
use super::menu::plain;
use crate::app::App;
use crate::console::Entry;

const EFFORTS: [&str; 5] = ["low", "medium", "high", "xhigh", "max"];

pub struct Effort;

impl Command for Effort {
    fn name(&self) -> &'static str {
        "effort"
    }

    fn description(&self) -> &'static str {
        "choose how hard the model thinks"
    }

    fn arguments(&self, _app: &App<'_>, _models: &[String]) -> Option<Vec<Entry>> {
        Some(plain(&EFFORTS))
    }

    fn run(&self, app: &mut App<'_>, args: &str) -> Result<(), String> {
        effort(app, args)
    }
}

fn effort(app: &mut App, wanted: &str) -> Result<(), String> {
    if wanted.is_empty() {
        let current = EFFORTS
            .iter()
            .position(|level| *level == app.session.effort());
        let picked = app
            .console
            .slide("Effort", &EFFORTS, current.unwrap_or(1))?;
        return match picked.and_then(|at| EFFORTS.get(at)) {
            Some(level) => effort(app, level),
            None => Ok(()),
        };
    }
    if !EFFORTS.contains(&wanted) {
        return Err(format!("choose one of: {}", EFFORTS.join(", ")));
    }
    app.session.set_effort(wanted)?;
    app.console.brief(&format!("Effort set to {wanted}"))
}
