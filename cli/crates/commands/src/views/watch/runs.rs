use super::hook::{reached, renewed};
use super::{shelf, shown, state};
use crate::app::App;
use crate::slash::back;
use builtin::watches::{Run, Trigger, Watch};
use toolbox::calendar::spoken;
use words::tr;

const SHOWN: usize = 20;

fn when(app: &App, ms: i64) -> String {
    let zone = app.console.zone();
    spoken(ms / 1000 + zone.offset)
}

fn about(app: &App, watch: &Watch) -> Vec<String> {
    let tally = shelf(app).tally(&watch.name);
    let mut lines = vec![super::said(watch), tr!("in {}", watch.folder)];
    if let Trigger::Webhook(hook) = &watch.trigger {
        lines.push(reached(app, &watch.name, hook));
    }
    if tally.last_ms > 0 {
        lines.push(tr!("last checked {}", when(app, tally.last_ms)));
    }
    if !tally.error.is_empty() {
        let error = words::translate(&tally.error);
        lines.push(tr!("the last check failed: {}", error));
    }
    lines
}

fn row(app: &App, run: &Run, running: &[crate::remote::Running]) -> String {
    let now = app.host.clock.now_ms();
    let title = match (run.title.is_empty(), run.source.is_empty()) {
        (false, _) => run.title.clone(),
        (true, true) => tr!("on the clock").to_string(),
        (true, false) => run.source.clone(),
    };
    format!(
        "{} · {title} · {}",
        when(app, run.started_ms),
        shown(state(run, running, now))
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
            Trigger::Clock => tr!("Run now"),
            Trigger::Poll(_) | Trigger::Event(_) => tr!("Check now"),
            Trigger::Webhook(_) => tr!("New address"),
        };
        let pause = if watch.paused {
            tr!("Resume")
        } else {
            tr!("Pause")
        };
        let mut choices: Vec<&str> = rows.iter().map(String::as_str).collect();
        choices.extend([now, pause, tr!("Remove"), back()]);
        let mut body = about(app, &watch);
        if runs.is_empty() {
            body.push(tr!("No run yet.").to_string());
        }
        if !note.is_empty() {
            body.push(note.clone());
        }
        let body: Vec<&str> = body.iter().map(String::as_str).collect();
        let Some(at) = app.console.choose(&watch.name, &body, &choices)? else {
            return Ok(String::new());
        };
        note = match (runs.get(at), at.checked_sub(runs.len())) {
            (Some(run), _) => open(app, &watch, run)?,
            (None, Some(0)) if matches!(watch.trigger, Trigger::Webhook(_)) => renewed(app, watch)?,
            (None, Some(0)) => soon(app, &watch)?,
            (None, Some(1)) => paused(app, watch)?,
            (None, Some(2)) => match removed(app, &watch.name)? {
                Some(said) => return Ok(said),
                None => String::new(),
            },
            _ => return Ok(String::new()),
        };
    }
}

fn open(app: &mut App, watch: &Watch, run: &Run) -> Result<String, String> {
    if !run.error.is_empty() {
        let error = words::translate(&run.error);
        return Ok(tr!("This run did not start: {}", error));
    }
    if run.session.is_empty() {
        return Ok(tr!("This run has no session yet; try again in a moment.").to_string());
    }
    let running = app
        .remote
        .sessions()
        .iter()
        .any(|each| each.id == run.session);
    let saved = app
        .kept()
        .list(&app.host.root)
        .iter()
        .any(|each| each.id == run.session);
    if !running && !saved {
        return Ok(tr!("This run ended before it saved a conversation.").to_string());
    }
    match app.remote.view(&watch.folder, &run.session) {
        Ok(()) => Ok(String::new()),
        Err(problem) => Ok(tr!("Cannot open the run: {}", problem)),
    }
}

fn soon(app: &App, watch: &Watch) -> Result<String, String> {
    if watch.paused {
        return Ok(tr!("Resume the watch first.").to_string());
    }
    let mut tally = shelf(app).tally(&watch.name);
    tally.last_ms = 0;
    shelf(app).keep_tally(&watch.name, &tally)?;
    app.console.note("watch run", &[("watch", &watch.name)]);
    app.remote.wake()?;
    Ok(tr!("It runs within 20 seconds.").to_string())
}

fn paused(app: &App, mut watch: Watch) -> Result<String, String> {
    watch.paused = !watch.paused;
    shelf(app).save(&watch)?;
    let did = match watch.paused {
        true => "watch pause",
        false => "watch resume",
    };
    app.console.note(did, &[("watch", &watch.name)]);
    if watch.paused {
        return Ok(tr!("{} is paused.", watch.name));
    }
    app.remote.wake()?;
    Ok(tr!("{} runs again.", watch.name))
}

fn removed(app: &App, name: &str) -> Result<Option<String>, String> {
    let body = [tr!(
        "Its runs are forgotten; their conversations stay in /resume."
    )];
    let asked = app
        .console
        .choose(&tr!("Remove {}?", name), &body, &[tr!("Remove"), back()])?;
    if asked != Some(0) {
        return Ok(None);
    }
    shelf(app).remove(name)?;
    app.console.note("watch remove", &[("watch", name)]);
    Ok(Some(tr!("{} was removed.", name)))
}
