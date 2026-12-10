mod repl;
pub mod startup;
mod turn;

use crate::commands;
use crate::screen::{Screen, Ui, lock};
use builtin::tools::connector;
use harness::{Host, Session};
use std::collections::VecDeque;
use std::io::Write;
use std::time::Duration;
use ui::theme::STAR;

pub use startup::run;

const POLL: Duration = Duration::from_millis(8);

pub struct App<'a, W: Write + Send> {
    pub ui: Ui<W>,
    pub screen: &'a Screen<W>,
    pub host: &'a Host<'a>,
    pub session: Session<'a>,
    pub services: connector::Shared,
    pub interactive: bool,
    pub queue: VecDeque<String>,
    pub leaving: bool,
}

impl<'a, W: Write + Send> App<'a, W> {
    pub fn new(
        ui: Ui<W>,
        screen: &'a Screen<W>,
        host: &'a Host<'a>,
        (session, services): (Session<'a>, connector::Shared),
        interactive: bool,
    ) -> Self {
        let app = App {
            ui,
            screen,
            host,
            session,
            services,
            interactive,
            queue: VecDeque::new(),
            leaving: false,
        };
        app.menus(&[]);
        let modes = app.session.modes();
        let footers = modes.iter().map(|(_, footer)| (*footer).to_string());
        lock(&app.ui).set_modes(footers.collect());
        app
    }

    pub fn menus(&self, models: &[String]) {
        commands::menus(self, models);
    }

    pub fn welcome(&self, root: &str) -> Result<(), String> {
        let mut term = lock(&self.ui);
        let theme = *term.theme();
        let lines = [
            format!("{} {}", theme.accent(STAR), theme.bold(sys::brand::name())),
            theme.dim(&format!("  {root}")),
        ];
        term.print(&lines.join("\n"))
    }

    pub fn shell(&mut self, command: &str) -> Result<(), String> {
        let output = self.session.shell(command)?;
        let theme = *lock(&self.ui).theme();
        let shown = if output.is_empty() {
            "(no output)"
        } else {
            &output
        };
        lock(&self.ui).print(&format!(
            "{} {}\n{}",
            theme.bold("!"),
            command.trim(),
            theme.dim(shown)
        ))
    }

    pub fn hint(&self) -> String {
        format!(
            "{} · {}% context",
            self.session.model(),
            self.context_percent()
        )
    }

    pub fn context_percent(&self) -> u64 {
        let window = self.session.window().max(1);
        (self.session.used() * 100 / window).min(100)
    }
}
