mod extension;
pub mod launcher;
mod phone;
mod repl;
pub mod startup;

use crate::screen::{Screen, Ui, lock};
use commands::App;
use std::io::Write;
use ui::theme::STAR;

pub use extension::Hub;
pub use phone::Phone;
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
        let names = modes.iter().map(|(name, _)| (*name).to_string());
        screen.remote.modes(names.collect(), app.session.mode());
        Repl { ui, screen, app }
    }

    pub fn welcome(&self, root: &str, note: &Option<String>) -> Result<(), String> {
        let mut term = lock(&self.ui);
        let theme = *term.theme();
        let mut lines = vec![
            format!("{} {}", theme.accent(STAR), theme.bold(sys::brand::name())),
            theme.dim(&format!("  {root}")),
        ];
        lines.extend(note.iter().map(|note| theme.dim(&format!("  {note}"))));
        term.print(&lines.join("\n"))
    }

    fn hint(&self) -> String {
        let remote = if self.screen.remote.linked() {
            " · remote control"
        } else {
            ""
        };
        format!(
            "{} · {}% context{remote}",
            self.app.session.model(),
            self.app.context_percent()
        )
    }
}
