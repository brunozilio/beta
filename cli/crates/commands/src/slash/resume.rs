use super::Command;
use crate::app::App;
use crate::console::Entry;
use builtin::store::{JsonFiles, Summary};
use harness::Resumed;
use toolbox::calendar::spoken;
use words::tr;

pub struct Resume;

impl Command for Resume {
    fn name(&self) -> &'static str {
        "resume"
    }

    fn description(&self) -> &'static str {
        tr!("continue an earlier conversation")
    }

    fn arguments(&self, app: &App<'_>, _models: &[String]) -> Option<Vec<Entry>> {
        let sessions = app.kept().list(&app.host.root);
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
    let sessions = app.kept().list(&app.host.root);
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
    let kept = app.kept();
    app.session.resume(&id, resumed(&kept, &id)?)?;
    if app.interactive {
        return crate::tally::replay(app.console, &app.session, &kept);
    }
    let count = app.session.messages().len();
    app.console.notice(&tr!(
        "Resumed {}: {} messages are back in context.",
        id,
        count
    ))
}

fn label(summary: &Summary, offset: i64) -> String {
    let title = if summary.title.trim().is_empty() {
        summary.id.as_str()
    } else {
        summary.title.as_str()
    };
    format!("{title} · {}", spoken(summary.touched / 1000 + offset))
}

pub fn resumed(kept: &JsonFiles, id: &str) -> Result<Resumed, String> {
    kept.claim(id)?;
    Ok(Resumed {
        messages: kept.load(id)?,
        calls: kept.calls(id),
        folders: crate::folders::existing(kept.files, kept.folders(id)),
    })
}
