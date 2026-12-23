use super::args::Asked;
use super::beside::{Beside, Over};
use super::front::{Printer, text};
use super::inbox::Inbox;
use super::turn::{chosen, pinned, stop, summary, told, turn};
use access::Permission;
use builtin::store::whose;
use commands::App;
use json::Value;
use remote::audit::By;
use sdk::{Block, Role};
use std::io::Write;
use std::thread;

pub const CARRIED: &str = "/agent";

pub fn serve<W: Write + Send>(
    app: &mut App,
    printer: &Printer<W>,
    asked: &Asked,
) -> Result<(), String> {
    let shell = app.host.lent.shell;
    let done = match printer.inbox() {
        None => talk(app, printer, asked),
        Some(inbox) => thread::scope(|scope| {
            let beside = Beside {
                shell,
                inbox,
                printer,
            };
            let _over = Over::of(inbox);
            scope.spawn(move || beside.watch());
            talk(app, printer, asked)
        }),
    };
    stop(shell);
    done
}

fn talk<W: Write + Send>(app: &mut App, printer: &Printer<W>, asked: &Asked) -> Result<(), String> {
    told_account(app, printer, asked);
    pinned(&mut app.session, &app.signins, asked)?;
    app.mode.set(chosen(&asked.mode)?);
    printer.follow(app.mode.index());
    let inbox = printer.inbox().cloned();
    if let Some(inbox) = &inbox {
        inbox.follow(app.mode.index());
    }
    printer.remember_in(app.mode.always());
    let mut running = None;
    told_model(app, printer, &mut running);
    if asked.prompt.is_empty() {
        let (models, _) = app.session.models();
        let ids: Vec<String> = models.into_iter().map(|model| model.id).collect();
        app.menus(&ids);
    } else {
        handled(app, printer, asked, (&asked.prompt, None));
        told_model(app, printer, &mut running);
    }
    while !app.leaving {
        let Some(message) = inbox.as_ref().and_then(Inbox::next) else {
            break;
        };
        match message.mode.as_deref().map(chosen).transpose() {
            Ok(at) => {
                at.into_iter().for_each(|at| app.mode.set(at));
                printer.shown(message.pictures);
                match &message.to {
                    Some(thread) => carried(app, printer, (thread, &message.text)),
                    None => handled(app, printer, asked, (&message.text, message.by.as_ref())),
                }
                printer.shown(Vec::new());
                told_model(app, printer, &mut running);
            }
            Err(error) => {
                told(printer, Err(error.clone()));
                done(printer, &message.text, Err(error));
            }
        }
    }
    Ok(())
}

fn told_account<W: Write + Send>(app: &App, printer: &Printer<W>, asked: &Asked) {
    let Some(model) = asked.model.as_deref() else {
        return;
    };
    let provider = model.split(':').next().unwrap_or_default();
    if app.signins.provider(provider).is_err() {
        return;
    }
    let person = crate::app::machine::personal();
    let place = (app.host.lent.files, app.host.home.as_str());
    let from = match app.signins.check(model) {
        Ok(()) => whose(place, person.as_ref(), model).map_or("", |source| source.name()),
        Err(_) => "none",
    };
    let fields = vec![("provider", text(provider)), ("from", text(from))];
    let _ = printer.event("account", fields);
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

pub(super) fn admitted(line: &str, by: Option<&By>) -> Result<(), String> {
    let drives = by.is_none_or(|by| by.who.role.allows(Permission::Drive));
    match plain(line) || drives {
        true => Ok(()),
        false => Err(
            "only an operator may run a command or a shell line here; ask an operator to run it"
                .to_string(),
        ),
    }
}

fn handled<W: Write + Send>(
    app: &mut App,
    printer: &Printer<W>,
    asked: &Asked,
    (line, by): (&str, Option<&By>),
) {
    let line = line.trim();
    let acting = printer.trail().map(|trail| trail.by());
    let allowed = admitted(line, by.or(acting.as_ref()));
    printer.busy(true, Vec::new());
    let outcome = match (allowed, asked.agent.as_deref()) {
        (Err(why), _) => Err(why),
        (Ok(()), Some(agent)) if plain(line) => {
            let kept = app.kept();
            let used = (app.host.clock, &kept, app.host.root.as_str());
            turn(&mut app.session, Some(agent), line, printer, used)
        }
        _ => handled_by_commands(app, printer, line),
    };
    told(printer, outcome.clone());
    printer.busy(false, Vec::new());
    done(printer, line, outcome);
}

fn carried<W: Write + Send>(app: &mut App, printer: &Printer<W>, (thread, said): (&str, &str)) {
    let about = vec![("thread", text(thread))];
    let _ = printer.event("carrying", about);
    let outcome = app.session.carry_on(printer, thread, said);
    done(printer, CARRIED, outcome.map(|_| ()));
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
        crate::app::machine::seat(app, &trail.by());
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
