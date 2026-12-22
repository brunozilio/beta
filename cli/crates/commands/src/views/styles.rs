use crate::app::App;
use crate::slash::back;
use words::tr;

use builtin::styles::{self, DEFAULT, KEY};

pub fn listed() -> Vec<&'static str> {
    let named = styles::all().into_iter().map(|style| style.name());
    std::iter::once(DEFAULT).chain(named).collect()
}

pub fn current(app: &App) -> String {
    styles::chosen(app.session.section(KEY))
}

pub fn open(app: &mut App, wanted: &str) -> Result<(), String> {
    if !wanted.is_empty() {
        let value = styles::checked(wanted)?;
        app.session.set_section(KEY, value)?;
        return app.console.brief(&tr!("Style set to {}", wanted));
    }
    let styles = listed();
    let current = current(app);
    let mut labels: Vec<String> = styles
        .iter()
        .map(|name| {
            let mark = if *name == current { "✓ " } else { "  " };
            format!("{mark}{name}")
        })
        .collect();
    labels.push(back().to_string());
    let shown: Vec<&str> = labels.iter().map(String::as_str).collect();
    let picked = app.console.pick(tr!("Choose a style"), &shown)?;
    match picked.and_then(|at| styles.get(at)) {
        Some(name) => open(app, name),
        None => Ok(()),
    }
}
