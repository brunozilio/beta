use crate::app::App;
use crate::commands::BACK;
use crate::screen::lock;
use builtin::tools::state;
use sdk::ports::Job;
use std::io::Write;
use ui::theme::{clip, strip};

const TITLE: &str = "Background commands";
const COMMAND_CHARS: usize = 60;
const LOG_LINES: usize = 30;
const SHOW: &str = "Show output";
const STOP: &str = "Stop";
const NONE: &str = "No background commands. The agent starts them with bash_background.";

fn label(job: &Job) -> String {
    format!(
        "{}  {} · {}",
        job.id,
        clip(&strip(&job.command), COMMAND_CHARS),
        state(job.exit)
    )
}

pub fn handle<W: Write + Send>(app: &mut App<W>) -> Result<(), String> {
    let jobs = app.host.shell.jobs();
    if jobs.is_empty() {
        return app.screen.notice(NONE);
    }
    let names: Vec<String> = jobs.iter().map(label).collect();
    if !app.interactive {
        return app.screen.notice(&names.join("\n"));
    }
    let mut labels: Vec<&str> = names.iter().map(String::as_str).collect();
    labels.push(BACK);
    let picked = lock(&app.ui).pick(TITLE, &labels, Vec::new())?;
    match picked.and_then(|at| jobs.get(at)) {
        Some(job) => manage(app, job),
        None => Ok(()),
    }
}

fn manage<W: Write + Send>(app: &mut App<W>, job: &Job) -> Result<(), String> {
    let mut actions = vec![SHOW];
    if job.exit.is_none() {
        actions.push(STOP);
    }
    actions.push(BACK);
    let heading = format!("{}: {}", job.id, clip(&strip(&job.command), COMMAND_CHARS));
    let picked = lock(&app.ui).pick(&heading, &actions, Vec::new())?;
    match picked.and_then(|at| actions.get(at)).copied() {
        Some(SHOW) => show(app, job),
        Some(STOP) => {
            app.host.shell.stop(&job.id)?;
            app.screen.notice(&format!("Stopped {}.", job.id))
        }
        _ => Ok(()),
    }
}

fn show<W: Write + Send>(app: &App<W>, job: &Job) -> Result<(), String> {
    let log = strip(&app.host.shell.log(&job.id)?);
    let theme = *lock(&app.ui).theme();
    let lines: Vec<&str> = log.lines().collect();
    let tail = lines.get(lines.len().saturating_sub(LOG_LINES)..);
    let mut shown = vec![label(job)];
    shown.extend(tail.unwrap_or_default().iter().map(|line| theme.dim(line)));
    if shown.len() == 1 {
        shown.push(theme.dim("(no output yet)"));
    }
    app.screen.notice(&shown.join("\n"))
}
