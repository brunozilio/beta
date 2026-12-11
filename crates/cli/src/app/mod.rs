mod begin;
mod extension;
mod farewell;
pub mod launcher;
mod phone;
mod repl;
pub mod startup;
pub(crate) mod workspace;

use crate::screen::{Screen, Ui};
use commands::App;
use std::io::Write;
use std::time::{Duration, Instant};
use sys::tr;

pub use extension::Hub;
pub use phone::{Phone, Started};
pub use startup::run;

pub struct Repl<'a, W: Write + Send + 'static> {
    pub ui: Ui<W>,
    pub screen: &'a Screen<W>,
    pub app: App<'a>,
    pub leave_idle: Option<Duration>,
    told: Vec<String>,
    heeded: Instant,
}

impl<'a, W: Write + Send + 'static> Repl<'a, W> {
    pub fn new(ui: Ui<W>, screen: &'a Screen<W>, app: App<'a>) -> Self {
        let modes = app.session.modes();
        let footers = modes.iter().map(|(_, footer)| (*footer).to_string());
        let _ = screen.modes(footers.collect());
        Repl {
            ui,
            screen,
            app,
            leave_idle: None,
            told: Vec::new(),
            heeded: Instant::now(),
        }
    }

    pub fn welcome(&self, root: &str, notes: &[String]) -> Result<(), String> {
        let mut lines = vec![format!("  {root}")];
        lines.extend(notes.iter().map(|note| format!("  {note}")));
        self.screen.welcome(lines)
    }

    fn prompt(&self) -> Result<(), String> {
        let session = &self.app.session;
        let model = format!("{} · {}", session.model(), session.effort());
        self.screen.prompt(&self.hint(), &model)
    }

    fn hint(&self) -> String {
        let remote = if self.screen.remote.linked() {
            tr!(" · remote control")
        } else {
            ""
        };
        let context = tr!("{}% context", self.app.context_percent());
        format!("{context}{remote}")
    }
}
