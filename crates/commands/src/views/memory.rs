use crate::app::App;
use crate::slash::back;
use crate::views::config::switch;
use builtin::hooks::guardrails::keep_out_of_git;
use builtin::memory::{self, AUTO_CONSOLIDATE, AUTO_MEMORY, INDEX};
use json::Value;
use words::tr;

const RULES: &str = "AGENTS.md";

#[derive(Clone, Copy)]
enum Row {
    AutoMemory,
    AutoConsolidate,
    Rules,
    Index,
    Folder,
}

const ROWS: [Row; 5] = [
    Row::AutoMemory,
    Row::AutoConsolidate,
    Row::Rules,
    Row::Index,
    Row::Folder,
];

impl Row {
    fn name(self) -> &'static str {
        match self {
            Row::AutoMemory => tr!("Auto memory"),
            Row::AutoConsolidate => tr!("Auto consolidation"),
            Row::Rules => tr!("Project rules"),
            Row::Index => tr!("Memory index"),
            Row::Folder => tr!("Open memory folder"),
        }
    }

    fn value(self, app: &App) -> String {
        match self {
            Row::AutoMemory => switch(on(app, AUTO_MEMORY)).to_string(),
            Row::AutoConsolidate => switch(on(app, AUTO_CONSOLIDATE)).to_string(),
            Row::Rules => RULES.to_string(),
            Row::Index => format!("{}/memory/{INDEX}", toolbox::brand::folder()),
            Row::Folder => String::new(),
        }
    }
}

fn on(app: &App, key: &str) -> bool {
    memory::on(app.session.section(key))
}

pub fn open(app: &mut App) -> Result<(), String> {
    loop {
        let rows = rows(app);
        let mut choices: Vec<&str> = rows.iter().map(String::as_str).collect();
        choices.push(back());
        let picked = app.console.pick(tr!("Memory"), &choices)?;
        match picked.and_then(|at| ROWS.get(at)) {
            Some(Row::AutoMemory) => flip(app, Row::AutoMemory, AUTO_MEMORY)?,
            Some(Row::AutoConsolidate) => flip(app, Row::AutoConsolidate, AUTO_CONSOLIDATE)?,
            Some(Row::Rules) => return edit(app, &format!("{}/{RULES}", root(app)), RULES),
            Some(Row::Index) => return edit_index(app),
            Some(Row::Folder) => return reveal(app),
            None => return Ok(()),
        }
    }
}

fn rows(app: &App) -> Vec<String> {
    let width = ROWS.iter().map(|row| row.name().chars().count()).max();
    let width = width.unwrap_or_default();
    let row = |row: &Row| format!("{:<width$}  {}", row.name(), row.value(app));
    ROWS.iter()
        .map(row)
        .map(|text| text.trim_end().to_string())
        .collect()
}

fn root(app: &App) -> String {
    app.host.root.trim_end_matches('/').to_string()
}

fn flip(app: &mut App, row: Row, key: &str) -> Result<(), String> {
    let on = !on(app, key);
    let kept = (!on).then_some(Value::Bool(false));
    app.session.set_section(key, kept)?;
    app.console
        .brief(&tr!("{} turned {}", row.name(), switch(on)))
}

fn index(app: &App) -> Result<String, String> {
    let path = format!("{}/{INDEX}", memory::folder(&app.host.root));
    if !app.host.lent.files.exists(&path) {
        app.host.lent.files.write(&path, "")?;
        keep_out_of_git(app.host.lent.files, &app.host.root);
    }
    Ok(path)
}

fn edit_index(app: &mut App) -> Result<(), String> {
    let path = index(app)?;
    let shown = format!("{}/memory/{INDEX}", toolbox::brand::folder());
    edit(app, &path, &shown)
}

fn edit(app: &mut App, path: &str, shown: &str) -> Result<(), String> {
    if !app.host.lent.files.exists(path) {
        app.host.lent.files.write(path, "")?;
    }
    let editor = app.console.edit(path)?;
    app.console.brief(&tr!(
        "Opened {} in {} · To use a different editor, set $EDITOR or $VISUAL",
        shown,
        editor
    ))
}

fn reveal(app: &mut App) -> Result<(), String> {
    index(app)?;
    app.console.reveal(&memory::folder(&app.host.root))
}
