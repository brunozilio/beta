use super::Command;
use crate::app::App;
use crate::console::Entry;
use crate::views::panel;
use sys::tr;

pub struct Resume;

impl Command for Resume {
    fn name(&self) -> &'static str {
        "resume"
    }

    fn description(&self) -> &'static str {
        tr!("continue an earlier conversation")
    }

    fn arguments(&self, app: &App<'_>, _models: &[String]) -> Option<Vec<Entry>> {
        let sessions = app.session.sessions();
        Some(
            sessions
                .iter()
                .map(|each| Entry::new(&each.id, &each.title))
                .collect(),
        )
    }

    fn run(&self, app: &mut App<'_>, args: &str) -> Result<(), String> {
        resume(app, args)
    }
}

fn resume(app: &mut App, wanted: &str) -> Result<(), String> {
    let sessions = app.session.sessions();
    let id = if wanted.is_empty() {
        let labels: Vec<String> = sessions
            .iter()
            .map(|each| format!("{}  {}", each.id, each.title))
            .collect();
        let labels: Vec<&str> = labels.iter().map(String::as_str).collect();
        let picked = app.console.pick(tr!("Resume a conversation"), &labels)?;
        match picked.and_then(|at| sessions.get(at)) {
            Some(found) => found.id.clone(),
            None if app.interactive => return Ok(()),
            None => {
                return app
                    .console
                    .notice(tr!("Nothing was resumed. Name one with /resume <id>."));
            }
        }
    } else {
        wanted.to_string()
    };
    app.session.resume(&id)?;
    let count = app.session.messages().len();
    let resumed = tr!("Resumed {}: {} messages are back in context.", id, count);
    if !app.interactive {
        return app.console.notice(&resumed);
    }
    match app.session.recap() {
        Ok(said) => panel::show(app, &resumed, &[&said]),
        Err(_) => app.console.brief(&resumed),
    }
}
