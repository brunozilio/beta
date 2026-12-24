use crate::app::App;
use crate::console::{Console, Meter, Tab};
use crate::views::usage;
use builtin::hooks::context::limit;
use builtin::modes::Current;
use harness::Glance;
use words::tr;

const KEY_GAP: usize = 3;

pub const STATUS: usize = 0;
pub const USAGE: usize = 1;
pub const CONTEXT: usize = 2;

pub fn show(app: &App, opened: usize) -> Result<(), String> {
    let seen = (&app.session.glance(), &app.mode, app.host.home.as_str());
    let tabs = tabs(app.console, seen);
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

fn tabs(console: &dyn Console, (glance, mode, home): (&Glance, &Current, &str)) -> Vec<Tab> {
    vec![
        (tr!("Status").to_string(), overview(glance, mode, home)),
        (tr!("Usage").to_string(), spent(console, glance)),
        (tr!("Context").to_string(), context(console, glance)),
    ]
}

fn spent(console: &dyn Console, glance: &Glance) -> Vec<String> {
    let mut lines = usage::limits(&console.zone(), &glance.plan_limits(words::code()));
    lines.push(String::new());
    lines.extend(usage::parts(&glance.spend()));
    lines
}

fn overview(glance: &Glance, mode: &Current, home: &str) -> Vec<String> {
    let rows = [
        (tr!("model"), shown(&glance.model).to_string()),
        (tr!("effort"), glance.effort.clone()),
        (tr!("mode"), mode.name().to_string()),
        (tr!("session"), glance.id.clone()),
        (tr!("context"), format!("{}%", glance.context_percent())),
        (tr!("usage"), usage::summary(&glance.spend().total())),
        (tr!("settings"), builtin::store::location(home)),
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

fn context(console: &dyn Console, glance: &Glance) -> Vec<String> {
    let usage = glance.usage;
    let slices = [
        (tr!("System prompt"), usage.system),
        (tr!("System tools"), usage.tools),
        (tr!("Agents"), usage.agents),
        (tr!("Skills"), usage.skills),
        (tr!("Messages"), usage.messages),
    ];
    console.gauge(&Meter {
        title: shown(&glance.model).to_string(),
        window: usage.window,
        buffer: usage
            .window
            .saturating_sub(limit(usage.window, glance.compact_at).min(usage.window)),
        slices: slices
            .into_iter()
            .map(|(label, tokens)| (label.to_string(), tokens))
            .collect(),
    })
}
