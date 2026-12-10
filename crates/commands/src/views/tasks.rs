use crate::app::App;
use crate::console::Tone;
use crate::slash::BACK;
use crate::views::panel;
use builtin::tools::state;
use sdk::ports::Job;
use sys::ansi::strip;

const TITLE: &str = "Background commands";
const COMMAND_CHARS: usize = 60;
const LOG_LINES: usize = 30;
const SHOW: &str = "Show output";
const STOP: &str = "Stop";
const NONE: &str = "No background commands. The agent starts them with bash_background.";

fn clip(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_string();
    }
    let kept: String = text.chars().take(max.saturating_sub(1)).collect();
    format!("{kept}…")
}

fn label(job: &Job) -> String {
    format!(
        "{}  {} · {}",
        job.id,
        clip(&strip(&job.command), COMMAND_CHARS),
        state(job.exit)
    )
}

pub fn handle(app: &mut App) -> Result<(), String> {
    let jobs = app.host.shell.jobs();
    if jobs.is_empty() {
        return panel::show(app, TITLE, &[NONE]);
    }
    let names: Vec<String> = jobs.iter().map(label).collect();
    if !app.interactive {
        return app.console.notice(&names.join("\n"));
    }
    let mut labels: Vec<&str> = names.iter().map(String::as_str).collect();
    labels.push(BACK);
    let picked = app.console.pick(TITLE, &labels)?;
    match picked.and_then(|at| jobs.get(at)) {
        Some(job) => manage(app, job),
        None => Ok(()),
    }
}

fn manage(app: &mut App, job: &Job) -> Result<(), String> {
    let mut actions = vec![SHOW];
    if job.exit.is_none() {
        actions.push(STOP);
    }
    actions.push(BACK);
    let heading = format!("{}: {}", job.id, clip(&strip(&job.command), COMMAND_CHARS));
    let picked = app.console.pick(&heading, &actions)?;
    match picked.and_then(|at| actions.get(at)).copied() {
        Some(SHOW) => show(app, job),
        Some(STOP) => {
            app.host.shell.stop(&job.id)?;
            app.console.brief(&format!("Stopped {}.", job.id))
        }
        _ => Ok(()),
    }
}

fn show(app: &App, job: &Job) -> Result<(), String> {
    let log = strip(&app.host.shell.log(&job.id)?);
    let dim = |line: &str| app.console.tone(Tone::Dim, line);
    let lines: Vec<&str> = log.lines().collect();
    let tail = lines.get(lines.len().saturating_sub(LOG_LINES)..);
    let mut shown: Vec<String> = tail
        .unwrap_or_default()
        .iter()
        .map(|line| dim(line))
        .collect();
    if shown.is_empty() {
        shown.push(dim("(no output yet)"));
    }
    let shown: Vec<&str> = shown.iter().map(String::as_str).collect();
    panel::show(app, &label(job), &shown)
}

#[cfg(test)]
mod tests {
    use super::clip;

    #[test]
    fn a_long_command_is_cut_to_the_limit_with_an_ellipsis_and_a_short_one_is_kept() {
        assert_eq!(clip("npm start", 60), "npm start");
        assert_eq!(clip("abcdef", 4), "abc…");
        assert_eq!(clip("abcd", 4), "abcd");
    }
}
