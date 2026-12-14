mod create;
mod hook;
mod listen;
mod runs;

use crate::app::App;
use crate::remote::Running;
use crate::slash::back;
use builtin::watches::{self, Run, Shelf, Watch};
use sys::tr;

pub use create::offer;

const NEEDS_YOU: &str = "needs you";
const STARTING_MS: i64 = 120_000;

pub(super) fn shelf<'a>(app: &'a App) -> Shelf<'a> {
    Shelf {
        files: app.host.lent.files,
        home: &app.host.home,
    }
}

pub(super) fn said(watch: &Watch) -> String {
    sys::words::translate(&watches::said(watch))
}

pub(super) fn state(run: &Run, running: &[Running], now_ms: i64) -> &'static str {
    if !run.error.is_empty() {
        return "did not start";
    }
    let found = running.iter().find(|each| each.id == run.session);
    match found.map(|each| each.state.as_str()) {
        Some("waiting") => NEEDS_YOU,
        Some("working") => "working",
        Some(_) => "idle",
        None if run.session.is_empty() && now_ms - run.started_ms < STARTING_MS => "starting",
        None if run.session.is_empty() => "did not start",
        None => "ended",
    }
}

pub(super) fn shown(state: &str) -> &'static str {
    match state {
        NEEDS_YOU => tr!("needs you"),
        "working" => tr!("working"),
        "idle" => tr!("idle"),
        "starting" => tr!("starting"),
        "ended" => tr!("ended"),
        _ => tr!("did not start"),
    }
}

fn none() -> &'static str {
    tr!(
        "No watch yet. A watch checks a service, waits for webhooks or runs on a clock while no terminal is open, and each run is a session you can open here."
    )
}

fn label(app: &App, watch: &Watch, running: &[Running]) -> String {
    let now = app.host.clock.now_ms();
    let runs = shelf(app).runs(&watch.name);
    let waiting = runs
        .iter()
        .filter(|run| state(run, running, now) == NEEDS_YOU)
        .count();
    let said = format!("{}  {}", watch.name, said(watch));
    match waiting {
        0 => said,
        count => format!("{said} · {count} {}", shown(NEEDS_YOU)),
    }
}

fn listing(app: &App) -> String {
    let (all, problems) = shelf(app).all();
    let lines = all
        .iter()
        .map(|watch| format!("{}  {}", watch.name, said(watch)));
    let problems = problems
        .iter()
        .map(|problem| sys::words::translate(problem));
    let lines: Vec<String> = lines.chain(problems).collect();
    if lines.is_empty() {
        none().to_string()
    } else {
        lines.join("\n")
    }
}

pub fn handle(app: &mut App, args: &str) -> Result<(), String> {
    if !app.interactive {
        return app.console.notice(&listing(app));
    }
    if !args.is_empty() {
        let note = runs::show(app, args)?;
        if note.is_empty() {
            return Ok(());
        }
        return app.console.brief(&note);
    }
    let mut note = String::new();
    loop {
        let (all, problems) = shelf(app).all();
        let problems: Vec<String> = problems
            .iter()
            .map(|problem| sys::words::translate(problem))
            .collect();
        let running = app.remote.sessions();
        let labels: Vec<String> = all
            .iter()
            .map(|watch| label(app, watch, &running))
            .collect();
        let mut choices: Vec<&str> = labels.iter().map(String::as_str).collect();
        choices.extend([tr!("New watch"), back()]);
        let mut body: Vec<&str> = problems.iter().map(String::as_str).collect();
        if all.is_empty() {
            body.push(none());
        }
        if !note.is_empty() {
            body.push(&note);
        }
        note = match app.console.choose(tr!("Watches"), &body, &choices)? {
            Some(at) if at < all.len() => runs::show(app, &all[at].name)?,
            Some(at) if at == all.len() => create::create(app)?,
            _ => return Ok(()),
        };
    }
}

#[cfg(test)]
mod tests;
