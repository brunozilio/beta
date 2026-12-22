use crate::app::App;
use crate::console::Seen;
use crate::extension::{Chromium, Overview};
use crate::slash::{CONNECTED, back};
use crate::views::panel;
use std::time::{Duration, Instant};
use words::tr;

const POLL: Duration = Duration::from_millis(500);

#[derive(Clone, Copy)]
enum Action {
    Disconnect,
    Reconnect,
    Back,
}

impl Action {
    fn label(self) -> &'static str {
        match self {
            Action::Disconnect => tr!("Disconnect"),
            Action::Reconnect => tr!("Reconnect"),
            Action::Back => back(),
        }
    }
}

fn waiting_note() -> &'static str {
    tr!("Waiting for the extension to connect…")
}

enum Step {
    Status,
    Choose,
    Load(String),
    Waiting,
    Done,
}

pub fn ready(app: &mut App) -> Result<bool, String> {
    if !app.extension.connected()?.is_empty() {
        return Ok(true);
    }
    handle(app)?;
    Ok(!app.extension.connected()?.is_empty())
}

pub fn handle(app: &mut App) -> Result<(), String> {
    if let Some(guide) = app.extension.guided() {
        return panel::show(app, tr!("Browser"), &[&guide]);
    }
    if !app.interactive {
        return app.console.notice(&app.extension.status()?);
    }
    let mut step = first(app)?;
    loop {
        step = match step {
            Step::Status => status(app)?,
            Step::Choose => choose(app)?,
            Step::Load(opened) => load(app, &opened)?,
            Step::Waiting => waiting(app)?,
            Step::Done => return Ok(()),
        };
    }
}

fn first(app: &App) -> Result<Step, String> {
    let overview = app.extension.overview()?;
    Ok(match overview.paused || !overview.browsers.is_empty() {
        true => Step::Status,
        false => Step::Choose,
    })
}

fn watch(app: &App, title: &str, body: &[String], choices: &[&str]) -> Result<Seen, String> {
    let before = app.extension.connected()?;
    let mut checked = Instant::now();
    let mut changed = || {
        if checked.elapsed() < POLL {
            return false;
        }
        checked = Instant::now();
        app.extension.connected().is_ok_and(|now| now != before)
    };
    let body: Vec<&str> = body.iter().map(String::as_str).collect();
    app.console.watch(title, &body, choices, &mut changed)
}

fn described(overview: &Overview, offered: bool) -> Vec<String> {
    let names: Vec<&str> = overview.browsers.iter().map(String::as_str).collect();
    let state = match (overview.paused, names.is_empty()) {
        (true, _) => format!("✗ {}", tr!("disconnected")),
        (false, true) => format!("✗ {}", tr!("not connected")),
        (false, false) => format!("{CONNECTED} {}", tr!("connected")),
    };
    let mut rows = vec![(tr!("Status:"), state)];
    if !names.is_empty() {
        rows.push((tr!("Browsers:"), names.join(", ")));
    }
    rows.push((tr!("Link:"), overview.role.clone()));
    rows.push((tr!("Extension:"), overview.folder.clone()));
    let mut lines = vec![String::new()];
    lines.extend(aligned(&rows));
    if overview.paused {
        lines.push(String::new());
        lines.push(tr!(
            "{} refuses the extension until you reconnect.",
            toolbox::brand::title()
        ));
    } else if !offered {
        lines.push(String::new());
        lines.push(tr!(
            "The browser tools reach the agent from the next {} session.",
            toolbox::brand::title()
        ));
    }
    lines
}

fn aligned(rows: &[(&str, String)]) -> Vec<String> {
    let width = rows
        .iter()
        .map(|(label, _)| label.chars().count())
        .max()
        .unwrap_or_default();
    rows.iter()
        .map(|(label, value)| format!("{label:<width$}  {value}"))
        .collect()
}

fn status(app: &App) -> Result<Step, String> {
    let overview = app.extension.overview()?;
    if !overview.paused && overview.browsers.is_empty() {
        return Ok(Step::Choose);
    }
    let actions: &[Action] = match overview.paused {
        true => &[Action::Reconnect, Action::Back],
        false => &[Action::Disconnect, Action::Reconnect, Action::Back],
    };
    let choices: Vec<&str> = actions.iter().map(|action| action.label()).collect();
    let action = match watch(
        app,
        tr!("Browser"),
        &described(&overview, app.extension.offered()),
        &choices,
    )? {
        Seen::Changed => return first(app),
        Seen::Closed => Action::Back,
        Seen::Picked(at) => actions.get(at).copied().unwrap_or(Action::Back),
    };
    match action {
        Action::Disconnect => app.extension.disconnect().map(|()| Step::Status),
        Action::Reconnect => app.extension.reconnect().map(|()| Step::Waiting),
        Action::Back => Ok(Step::Done),
    }
}

fn waiting(app: &App) -> Result<Step, String> {
    let body = vec![String::new(), waiting_note().to_string()];
    match watch(app, tr!("Browser"), &body, &[back()])? {
        Seen::Changed => Ok(Step::Status),
        Seen::Picked(_) | Seen::Closed => Ok(Step::Done),
    }
}

fn label(chromium: &Chromium) -> String {
    match chromium.default {
        true => tr!("{} (default)", chromium.name),
        false => chromium.name.clone(),
    }
}

fn choose(app: &App) -> Result<Step, String> {
    let found = app.extension.installed();
    let mut labels: Vec<String> = found.iter().map(label).collect();
    if labels.is_empty() {
        labels.push(tr!("Another Chromium browser").to_string());
    }
    labels.push(back().to_string());
    let choices: Vec<&str> = labels.iter().map(String::as_str).collect();
    let body = vec![
        String::new(),
        format!("{}  ✗ {}", tr!("Status:"), tr!("not connected")),
        String::new(),
        tr!("Which browser should load the extension?").to_string(),
    ];
    let at = match watch(
        app,
        tr!("Browser · step 1 of 2: choose the browser"),
        &body,
        &choices,
    )? {
        Seen::Changed => return Ok(Step::Status),
        Seen::Closed => return Ok(Step::Done),
        Seen::Picked(at) if at + 1 == choices.len() => return Ok(Step::Done),
        Seen::Picked(at) => at,
    };
    let opened = match found.get(at) {
        Some(chosen) => match app.extension.open(chosen) {
            Ok(()) => tr!("{} is open on chrome://extensions.", chosen.name),
            Err(problem) => format!("{problem}."),
        },
        None => tr!("Open chrome://extensions in your browser.").to_string(),
    };
    Ok(Step::Load(opened))
}

fn steps(opened: &str, folder: &str, note: &str) -> Vec<String> {
    [
        "",
        opened,
        "",
        tr!("1. Turn on Developer mode."),
        tr!("2. Click Load unpacked."),
        tr!("3. Pick this folder:"),
        "",
        &format!("   {folder}"),
        "",
        &format!(
            "   {}",
            tr!("In the macOS file window, Cmd+Shift+G lets you paste the path.")
        ),
        "",
        note,
    ]
    .iter()
    .map(|line| line.to_string())
    .collect()
}

fn load(app: &App, opened: &str) -> Result<Step, String> {
    let folder = app.extension.folder()?;
    let mut note = waiting_note().to_string();
    loop {
        match watch(
            app,
            tr!("Browser · step 2 of 2: load the extension"),
            &steps(opened, &folder, &note),
            &[tr!("Copy the path"), back()],
        )? {
            Seen::Changed => return Ok(Step::Status),
            Seen::Closed => return Ok(Step::Done),
            Seen::Picked(0) => {
                note = match app.extension.copy(&folder) {
                    true => format!("{} {}", tr!("Copied the path."), waiting_note()),
                    false => format!(
                        "{} {}",
                        tr!("Could not reach the clipboard; select the path above."),
                        waiting_note()
                    ),
                };
            }
            Seen::Picked(_) => return Ok(Step::Choose),
        }
    }
}
