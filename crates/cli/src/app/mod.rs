mod begin;
mod extension;
mod farewell;
mod front;
pub mod gateways;
pub mod launcher;
mod paired;
mod phone;
pub mod plugins;
mod repl;
pub mod startup;
mod trust;
pub(crate) mod workspace;

use crate::screen::{Screen, Ui, context};
use commands::App;
use std::io::Write;
use std::time::{Duration, Instant};

pub use extension::Hub;
pub use phone::{Phone, Started};
pub use startup::Providers;

pub fn run(providers: Providers) -> Result<(), String> {
    if let Ok(asked) = std::env::var(local::log::variable()) {
        local::log::start(&startup::home()?, &asked)?;
    }
    startup::run(providers)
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
        let modes = app.session.modes();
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
        let session = &self.app.session;
        let model = format!("{} · {}", session.model(), session.effort());
        self.screen.measure(session.window());
        self.screen.name(&named(&session.title()));
        self.screen
            .prompt(&context(session.used(), session.window()), &model)
    }
}

fn named(title: &str) -> String {
    let brand = sys::brand::title();
    match title.trim() {
        "" => brand,
        title => format!("{brand} · {title}"),
    }
}

#[cfg(test)]
mod tests {
    use super::named;

    #[test]
    fn the_terminal_title_is_the_brand_then_the_session_name() {
        let brand = sys::brand::title();
        assert_eq!(named(""), brand);
        assert_eq!(named("  "), brand);
        assert_eq!(named("Kiro sign-in"), format!("{brand} · Kiro sign-in"));
    }
}
