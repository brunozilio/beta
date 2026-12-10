mod extension;
mod repl;
pub mod startup;

use crate::screen::{Screen, Ui, lock};
use commands::App;
use std::io::Write;
use ui::theme::STAR;

pub use extension::Hub;
pub use startup::run;

pub struct Repl<'a, W: Write + Send> {
    pub ui: Ui<W>,
    pub screen: &'a Screen<W>,
    pub app: App<'a>,
}

impl<'a, W: Write + Send> Repl<'a, W> {
    pub fn new(ui: Ui<W>, screen: &'a Screen<W>, app: App<'a>) -> Self {
        let modes = app.session.modes();
        let footers = modes.iter().map(|(_, footer)| (*footer).to_string());
        lock(&ui).set_modes(footers.collect());
        Repl { ui, screen, app }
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

    fn hint(&self) -> String {
        format!(
            "{} · {}% context",
            self.app.session.model(),
            self.app.context_percent()
        )
    }
}
