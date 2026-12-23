use super::args::Asked;
use super::front::{Printer, object, text};
use harness::{Session, Spend};
use json::Value;
use sdk::ports::{Clock, Shell};
use std::io::Write;
use words::tr;

pub struct Machine<'a> {
    pub signins: &'a builtin::signin::Signins<'a>,
    pub clock: &'a dyn Clock,
    pub shell: &'a dyn Shell,
    pub kept: builtin::store::JsonFiles<'a>,
    pub root: &'a str,
}

pub fn once<W: Write + Send>(
    session: &mut Session,
    asked: &Asked,
    printer: &Printer<W>,
    (machine, mode): (&Machine, &builtin::modes::Current),
) -> Result<(), String> {
    pinned(session, machine.signins, asked)?;
    mode.set(chosen(&asked.mode)?);
    printer.follow(mode.index());
    let used = (machine.clock, &machine.kept, machine.root);
    let agent = asked.agent.as_deref();
    let first = turn(session, agent, &asked.prompt, printer, used);
    let Some(inbox) = printer.inbox() else {
        stop(machine.shell);
        return first;
    };
    told(printer, first);
    while let Some(message) = inbox.next() {
        let moved = message.mode.as_deref().map(chosen).transpose();
        match moved {
            Ok(at) => {
                at.into_iter().for_each(|at| mode.set(at));
                told(printer, turn(session, agent, &message.text, printer, used));
            }
            Err(error) => told(printer, Err(error)),
        }
    }
    stop(machine.shell);
    Ok(())
}

pub(super) fn pinned(
    session: &mut Session,
    signins: &builtin::signin::Signins,
    asked: &Asked,
) -> Result<(), String> {
    if asked.model.is_none() && asked.effort.is_none() {
        return Ok(());
    }
    let model = asked
        .model
        .as_deref()
        .unwrap_or(session.model())
        .to_string();
    signins.check(&model)?;
    session.pin(asked.model.as_deref(), asked.effort.as_deref())
}

pub(super) fn told<W: Write + Send>(printer: &Printer<W>, outcome: Result<(), String>) {
    if let Err(error) = outcome {
        printer.tell(object(vec![
            ("type", text("error")),
            ("text", text(&error)),
        ]));
    }
}

pub(super) type Used<'u> = (&'u dyn Clock, &'u builtin::store::JsonFiles<'u>, &'u str);

pub(super) fn turn<W: Write + Send>(
    session: &mut Session,
    agent: Option<&str>,
    prompt: &str,
    printer: &Printer<W>,
    (clock, kept, root): Used,
) -> Result<(), String> {
    let begun = clock.now_ms();
    printer.begin();
    if let Some(trail) = printer.trail() {
        trail.line(session.id(), prompt);
    }
    let answered = match agent {
        Some(agent) => session
            .delegate(printer, (agent, agent), prompt)
            .map(|(_, report)| report),
        None => sent(session, prompt, (kept, root)),
    };
    let answer = answered?;
    let took = clock.now_ms().saturating_sub(begun).max(0);
    let result = summary(session, &answer, took, printer.tools());
    printer.finish(&answer, result);
    Ok(())
}

fn sent(
    session: &mut Session,
    prompt: &str,
    (kept, root): (&builtin::store::JsonFiles, &str),
) -> Result<String, String> {
    let sent = session.send(prompt, None);
    if sent.is_ok() {
        let _ = commands::side::name(session, kept, root);
    }
    sent.map(|outcome| outcome.text)
        .map_err(|refusal| refusal.to_string())
}

pub(super) fn chosen(wanted: &str) -> Result<usize, String> {
    builtin::modes::named(wanted).map_err(|_| {
        let names: Vec<(&str, &str)> = builtin::modes::listed();
        let names: Vec<&str> = names.iter().map(|(name, _)| *name).collect();
        tr!(
            "there is no permission mode named {}; use one of: {}",
            wanted,
            names.join(", ")
        )
    })
}

pub(super) fn stop(shell: &dyn Shell) {
    let running = shell.jobs().into_iter().filter(|job| job.exit.is_none());
    for job in running {
        let _ = shell.stop(&job.id);
    }
}

fn number(value: u64) -> Value {
    Value::Number(value as f64)
}

pub(super) fn usage(spend: &Spend) -> Value {
    let total = spend.total();
    let mut fields = vec![
        ("calls", number(total.calls)),
        ("input", number(total.input)),
        ("output", number(total.output)),
        ("cache_read", number(total.cache_read)),
        ("cache_write", number(total.cache_write)),
        ("cost", Value::Number(total.cost.unwrap_or(0.0))),
        (
            "priced",
            Value::Bool(spend.calls().iter().all(|call| call.cost.is_some())),
        ),
    ];
    fields.extend(
        total
            .credits
            .map(|credits| ("credits", Value::Number(credits))),
    );
    object(fields)
}

fn counted(pairs: impl Iterator<Item = (String, u64)>) -> Value {
    Value::Object(pairs.map(|(name, count)| (name, number(count))).collect())
}

pub(super) fn summary(
    session: &Session,
    answer: &str,
    took: i64,
    tools: Vec<(String, u64)>,
) -> Value {
    let spend = session.spend();
    let models = spend.models().into_iter();
    object(vec![
        ("type", text("result")),
        ("text", text(answer)),
        ("session", text(session.id())),
        ("duration_ms", Value::Number(took as f64)),
        ("usage", usage(&spend)),
        (
            "models",
            counted(models.map(|spent| (spent.part, spent.calls))),
        ),
        ("tools", counted(tools.into_iter())),
    ])
}
