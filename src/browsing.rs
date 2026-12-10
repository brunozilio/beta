use crate::app::App;
use crate::commands::{BACK, CONNECTED};
use crate::screen::lock;
use browser::Overview;
use browser::setup::{self, Chromium};
use std::io::Write;
use std::time::{Duration, Instant};
use ui::terminal::Watched;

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

pub fn ready<W: Write + Send>(app: &mut App<W>) -> Result<bool, String> {
    if !browser::connected()?.is_empty() {
        return Ok(true);
    }
    handle(app)?;
    Ok(!browser::connected()?.is_empty())
}

pub fn handle<W: Write + Send>(app: &mut App<W>) -> Result<(), String> {
    if !app.interactive {
        return app.screen.notice(&browser::status()?);
    }
    let mut step = first()?;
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

fn first() -> Result<Step, String> {
    let overview = browser::overview()?;
    Ok(match overview.paused || !overview.browsers.is_empty() {
        true => Step::Status,
        false => Step::Choose,
    })
}

fn watch<W: Write + Send>(
    app: &App<W>,
    title: &str,
    body: &[String],
    choices: &[&str],
) -> Result<Watched, String> {
    let before = browser::connected()?;
    let mut checked = Instant::now();
    let mut changed = || {
        if checked.elapsed() < POLL {
            return false;
        }
        checked = Instant::now();
        browser::connected().is_ok_and(|now| now != before)
    };
    let body: Vec<&str> = body.iter().map(String::as_str).collect();
    lock(&app.ui).watch(title, &body, choices, &mut changed)
}

fn described(overview: &Overview) -> Vec<String> {
    let names: Vec<&str> = overview
        .browsers
        .iter()
        .map(|each| each.name.as_str())
        .collect();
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
    lines.push(format!("Extension:  {}", overview.folder.display()));
    if overview.paused {
        lines.push(String::new());
        lines.push(format!(
            "{} refuses the extension until you reconnect.",
            sys::brand::title()
        ));
    } else if !browser::offered() {
        lines.push(String::new());
        lines.push(format!(
            "The browser tools reach the agent from the next {} session.",
            sys::brand::title()
        ));
    }
    lines
}

fn status<W: Write + Send>(app: &App<W>) -> Result<Step, String> {
    let overview = browser::overview()?;
    if !overview.paused && overview.browsers.is_empty() {
        return Ok(Step::Choose);
    }
    let choices: &[&str] = match overview.paused {
        true => &PAUSED_CHOICES,
        false => &CONNECTED_CHOICES,
    };
    let action = match watch(app, TITLE, &described(&overview), choices)? {
        Watched::Changed => return first(),
        Watched::Closed => BACK,
        Watched::Picked(at) => choices.get(at).copied().unwrap_or(BACK),
    };
    match action {
        DISCONNECT => browser::disconnect().map(|()| Step::Status),
        RECONNECT => browser::reconnect().map(|()| Step::Waiting),
        _ => Ok(Step::Done),
    }
}

fn waiting<W: Write + Send>(app: &App<W>) -> Result<Step, String> {
    let body = vec![String::new(), WAITING.to_string()];
    match watch(app, TITLE, &body, &[BACK])? {
        Watched::Changed => Ok(Step::Status),
        Watched::Picked(_) | Watched::Closed => Ok(Step::Done),
    }
}

fn label(chromium: &Chromium) -> String {
    match chromium.default {
        true => format!("{} (default)", chromium.name),
        false => chromium.name.to_string(),
    }
}

fn choose<W: Write + Send>(app: &App<W>) -> Result<Step, String> {
    let found = setup::installed();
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
        Watched::Changed => return Ok(Step::Status),
        Watched::Closed => return Ok(Step::Done),
        Watched::Picked(at) if at + 1 == choices.len() => return Ok(Step::Done),
        Watched::Picked(at) => at,
    };
    let opened = match found.get(at) {
        Some(chosen) => match setup::open_extensions(chosen) {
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

fn load<W: Write + Send>(app: &App<W>, opened: &str) -> Result<Step, String> {
    let folder = browser::folder()?.to_string_lossy().into_owned();
    let mut note = WAITING.to_string();
    loop {
        match watch(app, LOAD, &steps(opened, &folder, &note), &LOAD_CHOICES)? {
            Watched::Changed => return Ok(Step::Status),
            Watched::Closed => return Ok(Step::Done),
            Watched::Picked(0) => {
                note = match setup::copy(&folder) {
                    true => format!("Copied the path. {WAITING}"),
                    false => {
                        format!("Could not reach the clipboard; select the path above. {WAITING}")
                    }
                };
            }
            Watched::Picked(_) => return Ok(Step::Choose),
        }
    }
}
