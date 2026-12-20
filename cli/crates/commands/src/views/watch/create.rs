use super::hook::on_a_webhook;
use super::listen::{on_an_event, servers};
use super::shelf;
use crate::app::App;
use crate::console::{Filled, Step};
use crate::slash::back;
use crate::views::connectors::catalog::Watching;
use builtin::tools::connector::{Kind, Service};
use builtin::watches::{Poll, Trigger, Watch, named};
use words::tr;
use words::translate;

const ALERT_EVERY: u64 = 15;

fn connected(app: &App, service: &str) -> bool {
    let rest = |each: &&Service| each.name == service && each.kind == Kind::Rest;
    app.services.held().iter().any(|each| rest(&each))
}

pub fn create(app: &mut App) -> Result<String, String> {
    let watches = app.catalog.watches.iter();
    let offered: Vec<Watching> = watches
        .filter(|each| connected(app, &each.service))
        .cloned()
        .collect();
    let labels: Vec<String> = offered.iter().map(|each| translate(&each.label)).collect();
    let mut choices: Vec<&str> = labels.iter().map(String::as_str).collect();
    let listens = !servers(app).is_empty();
    if listens {
        choices.push(tr!("On an MCP event"));
    }
    choices.extend([tr!("On a webhook"), tr!("On a clock"), back()]);
    let body = [tr!(
        "Each run is a session the daemon starts in this folder."
    )];
    let hooked = offered.len() + usize::from(listens);
    match app.console.choose(tr!("New watch"), &body, &choices)? {
        Some(at) if at < offered.len() => from_preset(app, &offered[at]),
        Some(at) if listens && at == offered.len() => {
            Ok(on_an_event(app).unwrap_or_else(|problem| problem))
        }
        Some(at) if at == hooked => Ok(on_a_webhook(app).unwrap_or_else(|problem| problem)),
        Some(at) if at == hooked + 1 => Ok(on_a_clock(app).unwrap_or_else(|problem| problem)),
        _ => Ok(String::new()),
    }
}

fn from_preset(app: &mut App, preset: &Watching) -> Result<String, String> {
    if shelf(app).get(&preset.name).is_ok() {
        return Ok(tr!("{} already exists.", preset.name));
    }
    let watch = Watch {
        name: preset.name.to_string(),
        folder: app.host.root.clone(),
        prompt: preset.prompt.to_string(),
        every: ALERT_EVERY,
        paused: false,
        workflow: String::new(),
        cron: String::new(),
        digest: String::new(),
        trigger: Trigger::Poll(Poll {
            service: preset.service.to_string(),
            path: preset.path.to_string(),
            items: preset.items.to_string(),
            key: preset.key.to_string(),
            title: preset.title.to_string(),
        }),
    };
    saved(app, &watch)
}

pub(super) fn step(header: &str, title: &str) -> Step {
    Step {
        header: header.to_string(),
        title: title.to_string(),
        ..Step::default()
    }
}

fn on_a_clock(app: &mut App) -> Result<String, String> {
    let steps = [
        step(
            tr!("Name"),
            tr!("A short name: lowercase letters, digits and dashes"),
        ),
        step(tr!("Every"), tr!("How many minutes between runs")),
        step(
            tr!("Prompt"),
            tr!("What each run does, as you would ask it"),
        ),
    ];
    let Filled::Done(answers) = app.console.form(&steps, tr!("Create"), true)? else {
        return Ok(String::new());
    };
    let [name, every, prompt] = answers.as_slice() else {
        return Ok(String::new());
    };
    let (name, every, prompt) = basics(app, name, every, prompt)?;
    let watch = Watch {
        name,
        folder: app.host.root.clone(),
        prompt,
        every,
        paused: false,
        workflow: String::new(),
        cron: String::new(),
        digest: String::new(),
        trigger: Trigger::Clock,
    };
    saved(app, &watch)
}

pub(super) fn basics(
    app: &App,
    name: &str,
    every: &str,
    prompt: &str,
) -> Result<(String, u64, String), String> {
    let name = name.trim();
    named(name)?;
    let every = every
        .trim()
        .parse::<u64>()
        .ok()
        .filter(|minutes| (1..=10_080).contains(minutes))
        .ok_or_else(|| tr!("give the minutes between runs as a whole number from 1 to 10080"))?;
    if prompt.trim().is_empty() {
        return Err(tr!("say what each run does").to_string());
    }
    if shelf(app).get(name).is_ok() {
        return Err(tr!("{} already exists; pick another name", name));
    }
    Ok((name.to_string(), every, prompt.trim().to_string()))
}

pub(super) fn saved(app: &mut App, watch: &Watch) -> Result<String, String> {
    shelf(app).save(watch)?;
    app.console.note("watch create", &[("watch", &watch.name)]);
    app.remote.wake()?;
    Ok(format!("{} {}.", watch.name, super::said(watch)))
}

pub fn offer(app: &mut App, service: &str) -> Result<(), String> {
    let Some(preset) = app.catalog.watching(service) else {
        return Ok(());
    };
    if !app.interactive || !connected(app, service) || shelf(app).get(&preset.name).is_ok() {
        return Ok(());
    }
    let body = [
        tr!(
            "Every {} minutes the daemon asks {} which monitors are alerting, without a model.",
            ALERT_EVERY,
            service
        ),
        tr!("Each new alert starts a run that follows the prompt the plugin gave this watch.")
            .to_string(),
    ];
    let body: Vec<&str> = body.iter().map(String::as_str).collect();
    let title = tr!("Watch {} alerts?", service);
    let choices = [tr!("Watch its alerts"), tr!("Not now")];
    if app.console.choose(&title, &body, &choices)? != Some(0) {
        return Ok(());
    }
    let said = from_preset(app, &preset)?;
    app.console
        .brief(&format!("{said} {}", tr!("Its runs show in /watch.")))
}
