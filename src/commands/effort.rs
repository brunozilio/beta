use super::Command;
use super::menu::plain;
use crate::app::App;
use crate::screen::lock;
use std::io::Write;
use ui::editor::MenuEntry;
use ui::slider::Slider;

const EFFORTS: [&str; 5] = ["low", "medium", "high", "xhigh", "max"];

pub struct Effort;

impl<W: Write + Send> Command<W> for Effort {
    fn name(&self) -> &'static str {
        "effort"
    }

    fn description(&self) -> &'static str {
        "choose how hard the model thinks"
    }

    fn arguments(&self, _app: &App<'_, W>, _models: &[String]) -> Option<Vec<MenuEntry>> {
        Some(plain(&EFFORTS))
    }

    fn run(&self, app: &mut App<'_, W>, args: &str) -> Result<(), String> {
        effort(app, args)
    }
}

fn effort<W: Write + Send>(app: &mut App<W>, wanted: &str) -> Result<(), String> {
    if wanted.is_empty() {
        let current = EFFORTS
            .iter()
            .position(|level| *level == app.session.effort());
        let slider = Slider::new("Effort", &EFFORTS, current.unwrap_or(1));
        let picked = lock(&app.ui).slide(slider)?;
        return match picked.and_then(|at| EFFORTS.get(at)) {
            Some(level) => effort(app, level),
            None => Ok(()),
        };
    }
    if !EFFORTS.contains(&wanted) {
        return Err(format!("choose one of: {}", EFFORTS.join(", ")));
    }
    app.session.set_effort(wanted)?;
    app.screen.brief(&format!("Effort set to {wanted}"))
}
