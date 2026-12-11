use super::args::Asked;
use super::front::{Printer, object, text};
use harness::{Session, Spent};
use json::Value;
use sdk::ports::{Clock, Shell};
use std::io::Write;
use std::sync::atomic::Ordering;
use sys::tr;

pub struct Machine<'a> {
    pub clock: &'a dyn Clock,
    pub shell: &'a dyn Shell,
}

pub fn once<W: Write + Send>(
    session: &mut Session,
    asked: &Asked,
    printer: &Printer<W>,
    machine: &Machine,
) -> Result<(), String> {
    let begun = machine.clock.now_ms();
    if asked.model.is_some() || asked.effort.is_some() {
        session.pin(asked.model.as_deref(), asked.effort.as_deref())?;
    }
    choose(session, &asked.mode)?;
    let sent = session.send(&asked.prompt, None);
    if sent.is_ok() {
        let _ = session.name(None);
    }
    stop(machine.shell);
    let outcome = sent.map_err(|refusal| refusal.to_string())?;
    let took = machine.clock.now_ms().saturating_sub(begun).max(0);
    let result = summary(session, &outcome.text, took, printer.tools());
    printer.finish(&outcome.text, result);
    Ok(())
}

fn choose(session: &Session, wanted: &str) -> Result<(), String> {
    let modes = session.modes();
    let names: Vec<&str> = modes.iter().map(|(name, _)| *name).collect();
    let at = names
        .iter()
        .position(|name| *name == wanted)
        .ok_or_else(|| {
            tr!(
                "there is no permission mode named {}; use one of: {}",
                wanted,
                names.join(", ")
            )
        })?;
    session.mode().store(at, Ordering::SeqCst);
    Ok(())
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
    let mut fields = vec![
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
    ];
    let edits = session.context_edits().map(number);
    fields.extend(edits.map(|edits| ("context_edits", edits)));
    object(fields)
}
