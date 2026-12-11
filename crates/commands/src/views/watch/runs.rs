use super::{shelf, state};
use crate::app::App;
use crate::slash::back;
use builtin::watches::{self, Run, Trigger, Watch};
use sys::calendar::spoken;

const SHOWN: usize = 20;
const CHECK_NOW: &str = "Check now";
const RUN_NOW: &str = "Run now";
const PAUSE: &str = "Pause";
const RESUME: &str = "Resume";
const REMOVE: &str = "Remove";
const NO_RUNS: &str = "No run yet.";

fn when(app: &App, ms: i64) -> String {
    let zone = app.console.zone();
    spoken(ms / 1000 + zone.offset)
}

fn about(app: &App, watch: &Watch) -> Vec<String> {
    let tally = shelf(app).tally(&watch.name);
    let mut lines = vec![watches::said(watch), format!("in {}", watch.folder)];
    if tally.last_ms > 0 {
        lines.push(format!("last checked {}", when(app, tally.last_ms)));
    }
    if !tally.error.is_empty() {
        lines.push(format!("the last check failed: {}", tally.error));
    }
    lines
}

fn row(app: &App, run: &Run, running: &[crate::remote::Running]) -> String {
    let now = app.host.clock.now_ms();
    let title = match (run.title.is_empty(), run.source.is_empty()) {
        (false, _) => run.title.clone(),
        (true, true) => "on the clock".to_string(),
        (true, false) => run.source.clone(),
    };
    format!(
        "{} · {title} · {}",
        when(app, run.started_ms),
        state(run, running, now)
    )
}

pub fn show(app: &mut App, name: &str) -> Result<String, String> {
    let mut note = String::new();
    loop {
        let watch = shelf(app).get(name)?;
        let runs: Vec<Run> = shelf(app).runs(name).into_iter().take(SHOWN).collect();
        let running = app.remote.sessions();
        let rows: Vec<String> = runs.iter().map(|run| row(app, run, &running)).collect();
        let now = match watch.trigger {
            Trigger::Clock => RUN_NOW,
            Trigger::Poll(_) => CHECK_NOW,
        };
        let pause = if watch.paused { RESUME } else { PAUSE };
        let mut choices: Vec<&str> = rows.iter().map(String::as_str).collect();
        choices.extend([now, pause, REMOVE, back()]);
        let mut body = about(app, &watch);
        if runs.is_empty() {
            body.push(NO_RUNS.to_string());
        }
        if !note.is_empty() {
            body.push(note.clone());
        }
        let body: Vec<&str> = body.iter().map(String::as_str).collect();
        let Some(at) = app.console.choose(&watch.name, &body, &choices)? else {
            return Ok(String::new());
        };
        note = match (runs.get(at), choices.get(at).copied()) {
            (Some(run), _) => open(app, &watch, run)?,
            (None, Some(CHECK_NOW | RUN_NOW)) => soon(app, &watch)?,
            (None, Some(PAUSE | RESUME)) => paused(app, watch)?,
            (None, Some(REMOVE)) => match removed(app, &watch.name)? {
                Some(said) => return Ok(said),
                None => String::new(),
            },
            _ => return Ok(String::new()),
        };
    }
}

fn open(app: &mut App, watch: &Watch, run: &Run) -> Result<String, String> {
    if !run.error.is_empty() {
        return Ok(format!("This run did not start: {}", run.error));
    }
    if run.session.is_empty() {
        return Ok("This run has no session yet; try again in a moment.".to_string());
    }
    let running = app
        .remote
        .sessions()
        .iter()
        .any(|each| each.id == run.session);
    let saved = app
        .session
        .sessions()
        .iter()
        .any(|each| each.id == run.session);
    if !running && !saved {
        return Ok("This run ended before it saved a conversation.".to_string());
    }
    match app.remote.view(&watch.folder, &run.session) {
        Ok(()) => Ok(String::new()),
        Err(problem) => Ok(format!("Cannot open the run: {problem}")),
    }
}

fn soon(app: &App, watch: &Watch) -> Result<String, String> {
    if watch.paused {
        return Ok("Resume the watch first.".to_string());
    }
    let mut tally = shelf(app).tally(&watch.name);
    tally.last_ms = 0;
    shelf(app).keep_tally(&watch.name, &tally)?;
    app.remote.wake()?;
    Ok("It runs within 20 seconds.".to_string())
}

fn paused(app: &App, mut watch: Watch) -> Result<String, String> {
    watch.paused = !watch.paused;
    shelf(app).save(&watch)?;
    if watch.paused {
        return Ok(format!("{} is paused.", watch.name));
    }
    app.remote.wake()?;
    Ok(format!("{} runs again.", watch.name))
}

fn removed(app: &App, name: &str) -> Result<Option<String>, String> {
    let body = ["Its runs are forgotten; their conversations stay in /resume."];
    let asked = app
        .console
        .choose(&format!("Remove {name}?"), &body, &["Remove", back()])?;
    if asked != Some(0) {
        return Ok(None);
    }
    shelf(app).remove(name)?;
    Ok(Some(format!("{name} was removed.")))
}
