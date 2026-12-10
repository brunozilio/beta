use crate::app::App;
use crate::console::Seen;
use crate::extension::{Chromium, Overview};
use crate::slash::{BACK, CONNECTED};
use std::time::{Duration, Instant};

const TITLE: &str = "Browser";
const CHOOSE: &str = "Browser · step 1 of 2: choose the browser";
const LOAD: &str = "Browser · step 2 of 2: load the extension";
const POLL: Duration = Duration::from_millis(500);
const OTHER: &str = "Another Chromium browser";
const DISCONNECT: &str = "Disconnect";
const RECONNECT: &str = "Reconnect";
const CONNECTED_CHOICES: [&str; 3] = [DISCONNECT, RECONNECT, BACK];
const PAUSED_CHOICES: [&str; 2] = [RECONNECT, BACK];
const LOAD_CHOICES: [&str; 2] = ["Copy the path", BACK];
const WAITING: &str = "Waiting for the extension to connect…";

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
        (true, _) => "✗ disconnected".to_string(),
        (false, true) => "✗ not connected".to_string(),
        (false, false) => format!("{CONNECTED} connected"),
    };
    let mut lines = vec![String::new(), format!("Status:     {state}")];
    if !names.is_empty() {
        lines.push(format!("Browsers:   {}", names.join(", ")));
    }
    lines.push(format!("Link:       {}", overview.role));
    lines.push(format!("Extension:  {}", overview.folder));
    if overview.paused {
        lines.push(String::new());
        lines.push(format!(
            "{} refuses the extension until you reconnect.",
            sys::brand::title()
        ));
    } else if !offered {
        lines.push(String::new());
        lines.push(format!(
            "The browser tools reach the agent from the next {} session.",
            sys::brand::title()
        ));
    }
    lines
}

fn status(app: &App) -> Result<Step, String> {
    let overview = app.extension.overview()?;
    if !overview.paused && overview.browsers.is_empty() {
        return Ok(Step::Choose);
    }
    let choices: &[&str] = match overview.paused {
        true => &PAUSED_CHOICES,
        false => &CONNECTED_CHOICES,
    };
    let action = match watch(
        app,
        TITLE,
        &described(&overview, app.extension.offered()),
        choices,
    )? {
        Seen::Changed => return first(app),
        Seen::Closed => BACK,
        Seen::Picked(at) => choices.get(at).copied().unwrap_or(BACK),
    };
    match action {
        DISCONNECT => app.extension.disconnect().map(|()| Step::Status),
        RECONNECT => app.extension.reconnect().map(|()| Step::Waiting),
        _ => Ok(Step::Done),
    }
}

fn waiting(app: &App) -> Result<Step, String> {
    let body = vec![String::new(), WAITING.to_string()];
    match watch(app, TITLE, &body, &[BACK])? {
        Seen::Changed => Ok(Step::Status),
        Seen::Picked(_) | Seen::Closed => Ok(Step::Done),
    }
}

fn label(chromium: &Chromium) -> String {
    match chromium.default {
        true => format!("{} (default)", chromium.name),
        false => chromium.name.clone(),
    }
}

fn choose(app: &App) -> Result<Step, String> {
    let found = app.extension.installed();
    let mut labels: Vec<String> = found.iter().map(label).collect();
    if labels.is_empty() {
        labels.push(OTHER.to_string());
    }
    labels.push(BACK.to_string());
    let choices: Vec<&str> = labels.iter().map(String::as_str).collect();
    let body = vec![
        String::new(),
        "Status:  ✗ not connected".to_string(),
        String::new(),
        "Which browser should load the extension?".to_string(),
    ];
    let at = match watch(app, CHOOSE, &body, &choices)? {
        Seen::Changed => return Ok(Step::Status),
        Seen::Closed => return Ok(Step::Done),
        Seen::Picked(at) if at + 1 == choices.len() => return Ok(Step::Done),
        Seen::Picked(at) => at,
    };
    let opened = match found.get(at) {
        Some(chosen) => match app.extension.open(chosen) {
            Ok(()) => format!("{} is open on chrome://extensions.", chosen.name),
            Err(problem) => format!("{problem}."),
        },
        None => "Open chrome://extensions in your browser.".to_string(),
    };
    Ok(Step::Load(opened))
}

fn steps(opened: &str, folder: &str, note: &str) -> Vec<String> {
    [
        "",
        opened,
        "",
        "1. Turn on Developer mode.",
        "2. Click Load unpacked.",
        "3. Pick this folder:",
        "",
        &format!("   {folder}"),
        "",
        "   In the macOS file window, Cmd+Shift+G lets you paste the path.",
        "",
        note,
    ]
    .iter()
    .map(|line| line.to_string())
    .collect()
}

fn load(app: &App, opened: &str) -> Result<Step, String> {
    let folder = app.extension.folder()?;
    let mut note = WAITING.to_string();
    loop {
        match watch(app, LOAD, &steps(opened, &folder, &note), &LOAD_CHOICES)? {
            Seen::Changed => return Ok(Step::Status),
            Seen::Closed => return Ok(Step::Done),
            Seen::Picked(0) => {
                note = match app.extension.copy(&folder) {
                    true => format!("Copied the path. {WAITING}"),
                    false => {
                        format!("Could not reach the clipboard; select the path above. {WAITING}")
                    }
                };
            }
            Seen::Picked(_) => return Ok(Step::Choose),
        }
    }
}
