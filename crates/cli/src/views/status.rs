use crate::app::App;
use crate::commands::CONNECTED;
use crate::screen::lock;
use crate::views::usage;
use std::io::Write;
use std::sync::atomic::Ordering;
use ui::gauge::{self, Gauge, Slice};
use ui::theme::Theme;

const NO_MODEL: &str = "no model chosen";

pub fn show<W: Write + Send>(app: &App<W>) -> Result<(), String> {
    let tabs = vec![
        ("Status".to_string(), overview(app)),
        ("Usage".to_string(), usage::parts(&app.session.spend())),
        ("Context".to_string(), context(app)),
        ("Providers".to_string(), providers(app)),
    ];
    if lock(&app.ui).panel(tabs.clone())? {
        return Ok(());
    }
    let pages: Vec<String> = tabs.into_iter().map(|(_, page)| page.join("\n")).collect();
    app.screen.notice(&pages.join("\n\n"))
}

fn overview<W: Write + Send>(app: &App<W>) -> Vec<String> {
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
        format!("settings   {}", session.config_path()),
    ]
}

fn providers<W: Write + Send>(app: &App<W>) -> Vec<String> {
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

pub fn context<W: Write + Send>(app: &App<W>) -> Vec<String> {
    let usage = app.session.usage();
    let slice = |label, tokens, paint| Slice {
        label,
        tokens,
        paint,
    };
    let slices = [
        slice("System prompt", usage.system, Theme::dim),
        slice("System tools", usage.tools, Theme::cyan),
        slice("Agents", usage.agents, Theme::blue_bright),
        slice("Skills", usage.skills, Theme::accent),
        slice("Messages", usage.messages, Theme::green),
    ];
    let model = app.session.model();
    let gauge = Gauge {
        model: if model.is_empty() { NO_MODEL } else { model },
        slices: &slices,
        buffer: usage.buffer,
        window: usage.window,
    };
    let theme = *lock(&app.ui).theme();
    gauge::render(&theme, &gauge)
}
