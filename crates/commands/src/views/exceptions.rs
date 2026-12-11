use crate::app::App;
use crate::slash::back;
use builtin::hooks::guardrails::{EXCEPTIONS, pattern};
use json::Value;
use sys::tr;

fn listed(app: &App) -> Vec<String> {
    let kept = app.session.section(EXCEPTIONS).and_then(Value::as_array);
    let texts = kept.unwrap_or_default().iter().filter_map(Value::as_str);
    texts.map(str::to_string).collect()
}

pub fn shown(app: &App) -> String {
    match listed(app).join("  ") {
        none if none.is_empty() => tr!("none").to_string(),
        all => all,
    }
}

pub fn open(app: &mut App) -> Result<(), String> {
    loop {
        let patterns = listed(app);
        let mut choices: Vec<&str> = patterns.iter().map(String::as_str).collect();
        choices.extend([tr!("Add paths"), back()]);
        let picked = app.console.pick(title(), &choices)?;
        match picked {
            Some(at) if at < patterns.len() => remove(app, patterns, at)?,
            Some(at) if at == patterns.len() => add(app, patterns)?,
            _ => return Ok(()),
        }
    }
}

fn title() -> &'static str {
    tr!("Paths the agent may edit in a main checkout; enter removes one")
}

fn remove(app: &mut App, mut patterns: Vec<String>, at: usize) -> Result<(), String> {
    let gone = patterns.remove(at);
    save(app, patterns)?;
    app.console
        .brief(&tr!("{} removed from the worktree exceptions", gone))
}

fn add(app: &mut App, mut patterns: Vec<String>) -> Result<(), String> {
    let asked = tr!(
        "Paths or globs relative to each repository, separated by spaces, such as notes.md or docs/**"
    );
    let Some(typed) = app.console.text(asked)? else {
        return Ok(());
    };
    let added = typed
        .split_whitespace()
        .map(pattern)
        .collect::<Result<Vec<String>, String>>()?;
    if added.is_empty() {
        return Ok(());
    }
    let fresh: Vec<String> = added
        .into_iter()
        .filter(|each| !patterns.contains(each))
        .collect();
    let said = fresh.join("  ");
    patterns.extend(fresh);
    save(app, patterns)?;
    if said.is_empty() {
        return Ok(());
    }
    app.console
        .brief(&tr!("{} added to the worktree exceptions", said))
}

fn save(app: &mut App, patterns: Vec<String>) -> Result<(), String> {
    let value = (!patterns.is_empty())
        .then(|| Value::Array(patterns.into_iter().map(Value::String).collect()));
    app.session.set_section(EXCEPTIONS, value)
}
