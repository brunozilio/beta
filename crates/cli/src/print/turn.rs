use super::args::Asked;
use super::front::{Printer, object, text};
use harness::{Session, Spent};
use json::Value;
use sdk::ports::{Clock, Shell};
use std::io::Write;
use words::tr;

pub struct Machine<'a> {
    pub signins: &'a builtin::signin::Signins<'a>,
    pub clock: &'a dyn Clock,
    pub shell: &'a dyn Shell,
    pub kept: builtin::store::JsonFiles<'a>,
}

pub fn once<W: Write + Send>(
    session: &mut Session,
    asked: &Asked,
    printer: &Printer<W>,
    (machine, mode): (&Machine, &builtin::modes::Current),
) -> Result<(), String> {
    let begun = machine.clock.now_ms();
    if asked.model.is_some() || asked.effort.is_some() {
        let model = asked
            .model
            .as_deref()
            .unwrap_or(session.model())
            .to_string();
        machine.signins.check(&model)?;
        session.pin(asked.model.as_deref(), asked.effort.as_deref())?;
    }
    mode.set(chosen(&asked.mode)?);
    let answered = match &asked.agent {
        Some(agent) => session
            .delegate(printer, (agent, agent), &asked.prompt)
            .map(|(_, report)| report),
        None => sent(session, &asked.prompt, &machine.kept),
    };
    stop(machine.shell);
    let answer = answered?;
    let took = machine.clock.now_ms().saturating_sub(begun).max(0);
    let result = summary(session, &answer, took, printer.tools());
    printer.finish(&answer, result);
    Ok(())
}

fn sent(
    session: &mut Session,
    prompt: &str,
    kept: &builtin::store::JsonFiles,
) -> Result<String, String> {
    let sent = session.send(prompt, None);
    if sent.is_ok() {
        let _ = commands::side::name(session, kept);
    }
    sent.map(|outcome| outcome.text)
        .map_err(|refusal| refusal.to_string())
}

fn chosen(wanted: &str) -> Result<usize, String> {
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

fn stop(shell: &dyn Shell) {
    let running = shell.jobs().into_iter().filter(|job| job.exit.is_none());
    for job in running {
        let _ = shell.stop(&job.id);
    }
}

fn number(value: u64) -> Value {
    Value::Number(value as f64)
}

fn usage(total: &Spent) -> Value {
    let mut fields = vec![
        ("calls", number(total.calls)),
        ("input", number(total.input)),
        ("output", number(total.output)),
        ("cache_read", number(total.cache_read)),
        ("cache_write", number(total.cache_write)),
        ("cost", Value::Number(total.cost.unwrap_or(0.0))),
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

fn summary(session: &Session, answer: &str, took: i64, tools: Vec<(String, u64)>) -> Value {
    let spend = session.spend();
    let models = spend.models().into_iter();
    object(vec![
        ("type", text("result")),
        ("text", text(answer)),
        ("session", text(session.id())),
        ("duration_ms", Value::Number(took as f64)),
        ("usage", usage(&spend.total())),
        (
            "models",
            counted(models.map(|spent| (spent.part, spent.calls))),
        ),
        ("tools", counted(tools.into_iter())),
    ])
}
