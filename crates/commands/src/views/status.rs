use crate::app::App;
use crate::console::Meter;
use crate::slash::CONNECTED;
use crate::views::usage;
use std::sync::atomic::Ordering;

const NO_MODEL: &str = "no model chosen";

pub fn show(app: &App) -> Result<(), String> {
    let tabs = vec![
        ("Status".to_string(), overview(app)),
        ("Usage".to_string(), spent(app)),
        ("Context".to_string(), context(app)),
        ("Providers".to_string(), providers(app)),
    ];
    if app.console.tabs(tabs.clone())? {
        return Ok(());
    }
    let pages: Vec<String> = tabs.into_iter().map(|(_, page)| page.join("\n")).collect();
    app.console.notice(&pages.join("\n\n"))
}

fn spent(app: &App) -> Vec<String> {
    let mut lines = usage::plan(&app.session.plan_limits());
    lines.push(String::new());
    lines.extend(usage::parts(&app.session.spend()));
    lines
}

fn overview(app: &App) -> Vec<String> {
    let session = &app.session;
    let modes = session.modes();
    let mode = session.mode().load(Ordering::SeqCst) % modes.len().max(1);
    let model = session.model();
    vec![
        format!(
            "model      {}",
            if model.is_empty() { NO_MODEL } else { model }
        ),
        format!("effort     {}", session.effort()),
        format!(
            "mode       {}",
            modes.get(mode).map_or("", |(name, _)| name)
        ),
        format!("session    {}", session.id()),
        format!("context    {}%", app.context_percent()),
        format!(
            "usage      {}",
            usage::summary(&app.session.spend().total())
        ),
        format!("settings   {}", session.settings_location()),
    ]
}

fn providers(app: &App) -> Vec<String> {
    let line = |each: &harness::Listed| {
        let mark = if each.connected { CONNECTED } else { "" };
        format!("{:<12} {} {mark}", each.info.id, each.info.label)
            .trim_end()
            .to_string()
    };
    let mut lines: Vec<String> = app.session.providers().iter().map(line).collect();
    lines.push(String::new());
    lines.push("Connect one with /connect <provider>.".to_string());
    lines
}

pub fn context(app: &App) -> Vec<String> {
    let model = app.session.model();
    let model = if model.is_empty() { NO_MODEL } else { model };
    let usage = app.session.usage();
    let slices = [
        ("System prompt", usage.system),
        ("System tools", usage.tools),
        ("Agents", usage.agents),
        ("Skills", usage.skills),
        ("Messages", usage.messages),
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
