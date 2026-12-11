use crate::app::App;
use crate::console::Meter;
use crate::views::usage;
use std::sync::atomic::Ordering;
use sys::tr;

const KEY_GAP: usize = 3;

pub const STATUS: usize = 0;
pub const USAGE: usize = 1;
pub const CONTEXT: usize = 2;

pub fn show(app: &App, opened: usize) -> Result<(), String> {
    let tabs = vec![
        (tr!("Status").to_string(), overview(app)),
        (tr!("Usage").to_string(), spent(app)),
        (tr!("Context").to_string(), context(app)),
    ];
    if app.console.tabs(tabs.clone(), opened)? {
        return Ok(());
    }
    let pages: Vec<String> = tabs
        .into_iter()
        .enumerate()
        .filter(|(at, _)| opened == STATUS || *at == opened)
        .map(|(_, (_, page))| page.join("\n"))
        .collect();
    app.console.notice(&pages.join("\n\n"))
}

fn spent(app: &App) -> Vec<String> {
    let mut lines = usage::limits(app.console, &app.session.plan_limits());
    lines.push(String::new());
    lines.extend(usage::parts(&app.session.spend()));
    lines
}

fn overview(app: &App) -> Vec<String> {
    let session = &app.session;
    let modes = session.modes();
    let mode = session.mode().load(Ordering::SeqCst) % modes.len().max(1);
    let rows = [
        (tr!("model"), shown(session.model()).to_string()),
        (tr!("effort"), session.effort().to_string()),
        (
            tr!("mode"),
            modes.get(mode).map_or("", |(name, _)| name).to_string(),
        ),
        (tr!("session"), session.id().to_string()),
        (tr!("context"), format!("{}%", app.context_percent())),
        (tr!("usage"), usage::summary(&app.session.spend().total())),
        (tr!("settings"), session.settings_location().to_string()),
    ];
    let width = rows
        .iter()
        .map(|(key, _)| key.chars().count())
        .max()
        .unwrap_or_default()
        + KEY_GAP;
    rows.iter()
        .map(|(key, value)| format!("{key:<width$}{value}"))
        .collect()
}

fn shown(model: &str) -> &str {
    if model.is_empty() {
        tr!("no model chosen")
    } else {
        model
    }
}

fn context(app: &App) -> Vec<String> {
    let model = shown(app.session.model());
    let usage = app.session.usage();
    let slices = [
        (tr!("System prompt"), usage.system),
        (tr!("System tools"), usage.tools),
        (tr!("Agents"), usage.agents),
        (tr!("Skills"), usage.skills),
        (tr!("Messages"), usage.messages),
    ];
    app.console.gauge(&Meter {
        title: model.to_string(),
        window: usage.window,
        buffer: usage.buffer,
        slices: slices
            .into_iter()
            .map(|(label, tokens)| (label.to_string(), tokens))
            .collect(),
    })
}
