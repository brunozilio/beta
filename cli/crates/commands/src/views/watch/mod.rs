mod create;
mod hook;
mod listen;
mod runs;

use crate::app::App;
use crate::slash::back;
use builtin::watches::{self, Run, Shelf, Watch};
use words::tr;

pub(super) fn shelf<'a>(app: &'a App) -> Shelf<'a> {
    Shelf {
        files: app.host.lent.files,
        home: &app.host.home,
    }
}

pub(super) fn said(watch: &Watch) -> String {
    words::translate(&watches::said(watch))
}

pub(super) fn state(run: &Run) -> &'static str {
    match (run.error.is_empty(), run.session.is_empty()) {
        (false, true) => tr!("did not start"),
        (false, false) => tr!("failed"),
        (true, _) if run.ended_ms > 0 => tr!("ended"),
        (true, _) => tr!("working"),
    }
}

fn none() -> &'static str {
    tr!("No watch yet.")
}

fn label(watch: &Watch) -> String {
    format!("{}  {}", watch.name, said(watch))
}

fn listing(app: &App) -> String {
    let (all, problems) = shelf(app).all();
    let lines = all.iter().map(label);
    let problems = problems.iter().map(|problem| words::translate(problem));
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
            .map(|problem| words::translate(problem))
            .collect();
        let labels: Vec<String> = all.iter().map(label).collect();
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
