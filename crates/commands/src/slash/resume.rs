use super::Command;
use crate::app::App;
use crate::console::Entry;
use crate::views::panel;
use harness::Summary;
use sys::calendar::spoken;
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
        let offset = app.console.zone().offset;
        let labels: Vec<String> = sessions.iter().map(|each| label(each, offset)).collect();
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
    app.console.replay(app.session.messages())?;
    match app.session.recap() {
        Ok(said) => panel::show(app, &resumed, &[&said]),
        Err(_) => app.console.brief(&resumed),
    }
}

fn label(summary: &Summary, offset: i64) -> String {
    let title = if summary.title.trim().is_empty() {
        summary.id.as_str()
    } else {
        summary.title.as_str()
    };
    format!("{title} · {}", spoken(summary.touched / 1000 + offset))
}
