use crate::app::App;
use crate::screen::lock;
use browser::setup::{self, Chromium};
use sdk::front::Front;
use std::io::Write;
use std::thread;
use std::time::{Duration, Instant};

const WAIT: Duration = Duration::from_secs(180);
const POLL: Duration = Duration::from_millis(300);
const LATER: &str = "No browser connected yet. Run /browser again after you load the extension.";

pub fn ready<W: Write + Send>(app: &mut App<W>) -> Result<bool, String> {
    if !browser::connected()?.is_empty() {
        return Ok(true);
    }
    handle(app)?;
    Ok(!browser::connected()?.is_empty())
}

pub fn handle<W: Write + Send>(app: &mut App<W>) -> Result<(), String> {
    let status = browser::status()?;
    let found = setup::installed();
    if !app.interactive || found.is_empty() || !browser::connected()?.is_empty() {
        return app.screen.notice(&status);
    }
    let names: Vec<String> = found.iter().map(label).collect();
    let labels: Vec<&str> = names.iter().map(String::as_str).collect();
    let picked = lock(&app.ui).pick("Load the extension in", &labels, Vec::new())?;
    let Some(chosen) = picked.and_then(|at| found.get(at)) else {
        return app.screen.notice(&status);
    };
    let folder = browser::folder()?.to_string_lossy().into_owned();
    let copied = match setup::copy(&folder) {
        true => {
            "its path is on the clipboard: paste it in the file window (on macOS press Cmd+Shift+G first)"
        }
        false => "type or paste its path in the file window",
    };
    let opened = match setup::open_extensions(chosen) {
        Ok(()) => format!("{} is open on its extensions page.", chosen.name),
        Err(problem) => problem,
    };
    app.screen.notice(&format!(
        "{opened}\n1. Turn on Developer mode.\n2. Click Load unpacked.\n3. Pick {folder}; {copied}.\nWaiting for the extension to connect; esc stops waiting."
    ))?;
    let screen = app.screen;
    let mut connected = Vec::new();
    app.waiting(|| {
        let until = Instant::now() + WAIT;
        while connected.is_empty() && Instant::now() < until && !screen.cancelled() {
            thread::sleep(POLL);
            connected = browser::connected()?;
        }
        Ok(())
    })?;
    match connected.first() {
        Some(name) => app.screen.notice(&format!(
            "Connected: {name}. The browser tools reach the agent from the next session."
        )),
        None => app.screen.notice(LATER),
    }
}

fn label(chromium: &Chromium) -> String {
    match chromium.default {
        true => format!("{} (default)", chromium.name),
        false => chromium.name.to_string(),
    }
}
