use super::shelf;
use crate::app::App;
use crate::console::{Filled, Step};
use crate::slash::back;
use crate::views::connectors::catalog::{WATCHES, Watching, watching};
use builtin::tools::connector::{Kind, Service};
use builtin::watches::{ALERT, Poll, Trigger, Watch, named};
use sys::tr;

const ALERT_EVERY: u64 = 15;

fn connected(app: &App, service: &str) -> bool {
    let rest = |each: &&Service| each.name == service && each.kind == Kind::Rest;
    app.services.held().iter().any(|each| rest(&each))
}

pub fn create(app: &mut App) -> Result<String, String> {
    let offered: Vec<&Watching> = WATCHES
        .iter()
        .filter(|each| connected(app, each.service))
        .collect();
    let mut choices: Vec<&str> = offered.iter().map(|each| (each.label)()).collect();
    choices.extend([tr!("On a clock"), back()]);
    let body = [tr!(
        "Each run is a session the daemon starts in this folder."
    )];
    match app.console.choose(tr!("New watch"), &body, &choices)? {
        Some(at) if at < offered.len() => from_preset(app, offered[at]),
        Some(at) if at == offered.len() => Ok(on_a_clock(app).unwrap_or_else(|problem| problem)),
        _ => Ok(String::new()),
    }
}

fn from_preset(app: &mut App, preset: &Watching) -> Result<String, String> {
    if shelf(app).get(preset.name).is_ok() {
        return Ok(tr!("{} already exists.", preset.name));
    }
    let watch = Watch {
        name: preset.name.to_string(),
        folder: app.host.root.clone(),
        prompt: ALERT.to_string(),
        every: ALERT_EVERY,
        paused: false,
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

fn step(header: &str, title: &str) -> Step {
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
    let watch = Watch {
        name: name.to_string(),
        folder: app.host.root.clone(),
        prompt: prompt.trim().to_string(),
        every,
        paused: false,
        trigger: Trigger::Clock,
    };
    saved(app, &watch)
}

fn saved(app: &mut App, watch: &Watch) -> Result<String, String> {
    shelf(app).save(watch)?;
    app.remote.wake()?;
    Ok(format!("{} {}.", watch.name, builtin::watches::said(watch)))
}

pub fn offer(app: &mut App, service: &str) -> Result<(), String> {
    let Some(preset) = watching(service) else {
        return Ok(());
    };
    if !app.interactive || !connected(app, service) || shelf(app).get(preset.name).is_ok() {
        return Ok(());
    }
    let body = [
        tr!(
            "Every {} minutes the daemon asks {} which monitors are alerting, without a model.",
            ALERT_EVERY,
            service
        ),
        tr!("Each new alert starts a run: the sre agent investigates, reading only, and a bug is filed only after the person on call approves it.").to_string(),
    ];
    let body: Vec<&str> = body.iter().map(String::as_str).collect();
    let title = tr!("Watch {} alerts?", service);
    let choices = [tr!("Watch its alerts"), tr!("Not now")];
    if app.console.choose(&title, &body, &choices)? != Some(0) {
        return Ok(());
    }
    let said = from_preset(app, preset)?;
    app.console
        .brief(&format!("{said} {}", tr!("Its runs show in /watch.")))
}
