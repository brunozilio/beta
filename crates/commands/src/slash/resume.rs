use super::Command;
use crate::app::App;
use crate::console::Entry;

pub struct Resume;

impl Command for Resume {
    fn name(&self) -> &'static str {
        "resume"
    }

    fn description(&self) -> &'static str {
        "continue an earlier conversation"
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
        let picked = app.console.pick("Resume a conversation", &labels)?;
        match picked.and_then(|at| sessions.get(at)) {
            Some(found) => found.id.clone(),
            None => {
                return app
                    .console
                    .notice("Nothing was resumed. Name one with /resume <id>.");
            }
        }
    } else {
        wanted.to_string()
    };
    app.session.resume(&id)?;
    let count = app.session.messages().len();
    app.console.notice(&format!(
        "Resumed {id}: {count} messages are back in context."
    ))?;
    if !app.interactive {
        return Ok(());
    }
    match app.session.recap() {
        Ok(said) => app.console.notice(&format!("Recap · {said}")),
        Err(_) => Ok(()),
    }
}
