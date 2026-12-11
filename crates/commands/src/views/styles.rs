use crate::app::App;
use crate::slash::back;

const DEFAULT: (&str, &str) = ("default", "The agent's own way of answering");
const TITLE: &str = "Choose a style";

pub fn listed(app: &App) -> Vec<(&'static str, &'static str)> {
    std::iter::once(DEFAULT)
        .chain(app.session.styles())
        .collect()
}

pub fn open(app: &mut App, wanted: &str) -> Result<(), String> {
    if !wanted.is_empty() {
        app.session.set_style(wanted)?;
        return app.console.brief(&format!("Style set to {wanted}"));
    }
    let styles = listed(app);
    let current = app.session.style().to_string();
    let mut labels: Vec<String> = styles
        .iter()
        .map(|(name, about)| {
            let mark = if *name == current { "✓ " } else { "  " };
            format!("{mark}{name}  {about}")
        })
        .collect();
    labels.push(back().to_string());
    let shown: Vec<&str> = labels.iter().map(String::as_str).collect();
    let picked = app.console.pick(TITLE, &shown)?;
    match picked.and_then(|at| styles.get(at)) {
        Some((name, _)) => open(app, name),
        None => Ok(()),
    }
}
