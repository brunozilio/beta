use super::args::Asked;
use super::front::{Printer, text};
use super::inbox::Inbox;
use super::turn::{chosen, pinned, stop, summary, told, turn};
use commands::App;
use json::Value;
use sdk::{Block, Role};
use std::io::Write;

pub fn serve<W: Write + Send>(
    app: &mut App,
    printer: &Printer<W>,
    asked: &Asked,
) -> Result<(), String> {
    pinned(&mut app.session, &app.signins, asked)?;
    app.mode.set(chosen(&asked.mode)?);
    printer.follow(app.mode.index());
    printer.remember_in(app.mode.always());
    let mut running = None;
    told_model(app, printer, &mut running);
    if asked.prompt.is_empty() {
        let (models, _) = app.session.models();
        let ids: Vec<String> = models.into_iter().map(|model| model.id).collect();
        app.menus(&ids);
    } else {
        handled(app, printer, asked, &asked.prompt);
        told_model(app, printer, &mut running);
    }
    let inbox = printer.inbox().cloned();
    while !app.leaving {
        let Some(message) = inbox.as_ref().and_then(Inbox::next) else {
            break;
        };
        match message.mode.as_deref().map(chosen).transpose() {
            Ok(at) => {
                at.into_iter().for_each(|at| app.mode.set(at));
                handled(app, printer, asked, &message.text);
                told_model(app, printer, &mut running);
            }
            Err(error) => {
                told(printer, Err(error.clone()));
                done(printer, &message.text, Err(error));
            }
        }
    }
    stop(app.host.lent.shell);
    Ok(())
}

fn told_model<W: Write + Send>(
    app: &App,
    printer: &Printer<W>,
    running: &mut Option<(String, String)>,
) {
    let now = (
        app.session.model().to_string(),
        app.session.effort().to_string(),
    );
    if running.as_ref() != Some(&now) {
        let fields = vec![("model", text(&now.0)), ("effort", text(&now.1))];
        let _ = printer.event("model", fields);
        *running = Some(now);
    }
}

fn plain(line: &str) -> bool {
    !line.starts_with('/') && !line.starts_with('!')
}

fn handled<W: Write + Send>(app: &mut App, printer: &Printer<W>, asked: &Asked, line: &str) {
    let line = line.trim();
    printer.busy(true, Vec::new());
    let outcome = match asked.agent.as_deref() {
        Some(agent) if plain(line) => {
            let kept = app.kept();
            let used = (app.host.clock, &kept);
            turn(&mut app.session, Some(agent), line, printer, used)
        }
        _ => handled_by_commands(app, printer, line),
    };
    told(printer, outcome.clone());
    printer.busy(false, Vec::new());
    done(printer, line, outcome);
}

fn handled_by_commands<W: Write + Send>(
    app: &mut App,
    printer: &Printer<W>,
    line: &str,
) -> Result<(), String> {
    let begun = app.host.clock.now_ms();
    let before = (app.session.id().to_string(), app.session.messages().len());
    printer.begin();
    if let Some(trail) = printer.trail() {
        trail.line(app.session.id(), line);
    }
    commands::handle(app, line)?;
    if turned(app, &before) {
        let took = app.host.clock.now_ms().saturating_sub(begun).max(0);
        let answer = answer(app.session.messages());
        let result = summary(&app.session, &answer, took, printer.tools());
        printer.finish(&answer, result);
    }
    Ok(())
}

fn turned(app: &App, (id, count): &(String, usize)) -> bool {
    app.session.id() == id && app.session.messages().len() > *count
}

pub fn answer(messages: &[sdk::Message]) -> String {
    let last = messages
        .last()
        .filter(|message| message.role == Role::Assistant);
    let blocks = last
        .map(|message| message.blocks.iter())
        .into_iter()
        .flatten();
    let texts = blocks.filter_map(|block| match block {
        Block::Text(said) => Some(said.as_str()),
        _ => None,
    });
    texts.collect::<Vec<&str>>().join("")
}

fn done<W: Write + Send>(printer: &Printer<W>, line: &str, outcome: Result<(), String>) {
    let mut fields = vec![("line", text(line)), ("ok", Value::Bool(outcome.is_ok()))];
    if let Err(error) = outcome {
        fields.push(("error", text(&error)));
    }
    let _ = printer.event("done", fields);
}

#[cfg(test)]
mod tests;
