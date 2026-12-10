use super::Command;
use super::menu::entry;
use crate::app::App;
use crate::screen::lock;
use std::io::Write;
use ui::editor::MenuEntry;

const DEFAULT: (&str, &str) = ("default", "The agent's own way of answering");

pub struct Style;

impl<W: Write + Send> Command<W> for Style {
    fn name(&self) -> &'static str {
        "style"
    }

    fn description(&self) -> &'static str {
        "choose how the agent answers: concise, proactive, explanatory, learning"
    }

    fn arguments(&self, app: &App<'_, W>, _models: &[String]) -> Option<Vec<MenuEntry>> {
        let styles = std::iter::once(DEFAULT).chain(app.session.styles());
        Some(styles.map(|(name, about)| entry(name, about)).collect())
    }

    fn run(&self, app: &mut App<'_, W>, args: &str) -> Result<(), String> {
        let wanted = args.trim();
        if !wanted.is_empty() {
            app.session.set_style(wanted)?;
            return app.screen.brief(&format!("Style set to {wanted}"));
        }
        let styles: Vec<(&str, &str)> = std::iter::once(DEFAULT)
            .chain(app.session.styles())
            .collect();
        let current = app.session.style().to_string();
        let labels: Vec<String> = styles
            .iter()
            .map(|(name, about)| {
                let mark = if *name == current { "✓ " } else { "  " };
                format!("{mark}{name}  {about}")
            })
            .collect();
        let shown: Vec<&str> = labels.iter().map(String::as_str).collect();
        let picked = lock(&app.ui).pick("Choose a style", &shown, Vec::new())?;
        match picked.and_then(|at| styles.get(at)) {
            Some((name, _)) => self.run(app, name),
            None => Ok(()),
        }
    }
}
