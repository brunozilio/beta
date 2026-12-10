use super::Command;
use crate::app::App;
use crate::console::Entry;

const DEFAULT: (&str, &str) = ("default", "The agent's own way of answering");

pub struct Style;

impl Command for Style {
    fn name(&self) -> &'static str {
        "style"
    }

    fn description(&self) -> &'static str {
        "choose how the agent answers: concise, proactive, explanatory, learning"
    }

    fn arguments(&self, app: &App<'_>, _models: &[String]) -> Option<Vec<Entry>> {
        let styles = std::iter::once(DEFAULT).chain(app.session.styles());
        Some(
            styles
                .map(|(name, about)| Entry::new(name, about))
                .collect(),
        )
    }

    fn run(&self, app: &mut App<'_>, args: &str) -> Result<(), String> {
        let wanted = args.trim();
        if !wanted.is_empty() {
            app.session.set_style(wanted)?;
            return app.console.brief(&format!("Style set to {wanted}"));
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
        let picked = app.console.pick("Choose a style", &shown)?;
        match picked.and_then(|at| styles.get(at)) {
            Some((name, _)) => self.run(app, name),
            None => Ok(()),
        }
    }
}
