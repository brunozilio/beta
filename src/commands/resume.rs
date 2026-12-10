use super::Command;
use super::menu::entry;
use crate::app::App;
use crate::screen::lock;
use std::io::Write;
use ui::editor::MenuEntry;

pub struct Resume;

impl<W: Write + Send> Command<W> for Resume {
    fn name(&self) -> &'static str {
        "resume"
    }

    fn description(&self) -> &'static str {
        "continue an earlier conversation"
    }

    fn arguments(&self, app: &App<'_, W>, _models: &[String]) -> Option<Vec<MenuEntry>> {
        let sessions = app.session.sessions();
        Some(
            sessions
                .iter()
                .map(|each| entry(&each.id, &each.title))
                .collect(),
        )
    }

    fn run(&self, app: &mut App<'_, W>, args: &str) -> Result<(), String> {
        resume(app, args)
    }
}

fn resume<W: Write + Send>(app: &mut App<W>, wanted: &str) -> Result<(), String> {
    let sessions = app.session.sessions();
    let id = if wanted.is_empty() {
        let labels: Vec<String> = sessions
            .iter()
            .map(|each| format!("{}  {}", each.id, each.title))
            .collect();
        let labels: Vec<&str> = labels.iter().map(String::as_str).collect();
        let picked = lock(&app.ui).pick("Resume a conversation", &labels, Vec::new())?;
        match picked.and_then(|at| sessions.get(at)) {
            Some(found) => found.id.clone(),
            None => {
                return app
                    .screen
                    .notice("Nothing was resumed. Name one with /resume <id>.");
            }
        }
    } else {
        wanted.to_string()
    };
    app.session.resume(&id)?;
    let count = app.session.messages().len();
    app.screen.notice(&format!(
        "Resumed {id}: {count} messages are back in context."
    ))?;
    if !app.interactive {
        return Ok(());
    }
    match app.session.recap() {
        Ok(said) => app.screen.notice(&format!("Recap · {said}")),
        Err(_) => Ok(()),
    }
}
