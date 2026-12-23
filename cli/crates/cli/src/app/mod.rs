mod begin;
pub(crate) mod by_hand;
pub(crate) mod desktop;
pub mod detached;
mod dispatch;
mod extension;
pub(crate) mod farewell;
pub(crate) mod front;
pub mod gateways;
mod guest;
pub mod launcher;
pub(crate) mod launching;
pub(crate) mod machine;
mod paired;
pub(crate) mod phone;
pub mod plugins;
mod reacher;
mod relayed;
mod repl;
pub mod sandbox;
pub mod startup;
mod telemetry;
pub(crate) mod trust;
pub(crate) mod workspace;

use crate::screen::{Screen, Ui, context};
use commands::App;
use std::io::Write;
use std::path::Path;
use std::time::{Duration, Instant};
use words::tr;

pub use extension::Hub;
pub use phone::{Phone, Started};
pub use startup::Providers;

pub fn started_by_the_daemon() -> bool {
    phone::started() == Started::Phone
}

pub fn run() -> Result<(), String> {
    if let Ok(asked) = std::env::var(local::log::variable()) {
        local::log::start(&startup::home()?, &asked)?;
    }
    dispatch::run()
}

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
        let modes = builtin::modes::listed();
        let named = modes
            .iter()
            .map(|(name, footer)| ((*name).to_string(), (*footer).to_string()));
        let _ = screen.modes(named.collect());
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
        if remote::audit::waiting(Path::new(&self.app.host.home)) > 0 {
            self.screen.brief(tr!(
                "The audit cannot be written to logs/audit.jsonl; free the disk or fix the folder."
            ))?;
        }
        let session = &self.app.session;
        if let Some(trail) = self.screen.trail() {
            trail.opened(session.id());
        }
        let model = format!("{} · {}", session.model(), session.effort());
        self.screen.measure(session.window());
        let title = self.app.kept().heading(session.id(), session.messages());
        self.screen.name(&named(&title));
        self.screen
            .prompt(&context(session.used(), session.window()), &model)
    }
}

fn named(title: &str) -> String {
    let brand = toolbox::brand::title();
    match title.trim() {
        "" => brand,
        title => format!("{brand} · {title}"),
    }
}

#[cfg(test)]
mod tests;
