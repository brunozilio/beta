use super::front::{Printer, object, text};
use super::inbox::Inbox;
use json::Value;
use sdk::ports::{Job, Shell};
use std::collections::BTreeMap;
use std::io::Write;
use std::time::Duration;

const EVERY: Duration = Duration::from_millis(500);
const TAIL: u64 = 4_000;

pub trait Telling: Sync {
    fn tell(&self, event: Value);
    fn named(&self, job: &str) -> Option<String>;
    fn say_to(&self, thread: &str, said: &str);
    fn halt(&self, thread: &str);
}

impl<W: Write + Send> Telling for Printer<W> {
    fn tell(&self, event: Value) {
        self.tell_aside(event);
    }

    fn named(&self, job: &str) -> Option<String> {
        self.named(job)
    }

    fn say_to(&self, thread: &str, said: &str) {
        self.tell_agent(thread, said);
    }

    fn halt(&self, thread: &str) {
        self.stop_agent(thread);
    }
}

pub struct Beside<'a> {
    pub shell: &'a dyn Shell,
    pub inbox: &'a Inbox,
    pub printer: &'a dyn Telling,
}

pub struct Over<'a>(&'a Inbox);

impl<'a> Over<'a> {
    pub fn of(inbox: &'a Inbox) -> Over<'a> {
        inbox.watched();
        Over(inbox)
    }
}

impl Drop for Over<'_> {
    fn drop(&mut self) {
        self.0.finish();
    }
}

fn number(value: u64) -> Value {
    Value::Number(value as f64)
}

fn asked(said: &Value, name: &str) -> Option<u64> {
    let number = said.get(name).and_then(Value::as_f64);
    number.filter(|number| *number >= 0.0).map(|at| at as u64)
}

impl Beside<'_> {
    fn job(&self, job: &Job) {
        let mut fields = vec![
            ("type", text("job")),
            ("id", text(&job.id)),
            ("command", text(&job.command)),
        ];
        fields.extend(
            self.printer
                .named(&job.id)
                .map(|name| ("name", text(&name))),
        );
        if let Some(exit) = job.exit {
            fields.push(("exit", Value::Number(f64::from(exit))));
            let end = self.shell.printed(&job.id, None).map_or(0, |all| all.end);
            let from = Some(end.saturating_sub(TAIL));
            let last = self.shell.printed(&job.id, from).unwrap_or_default();
            fields.push(("tail", text(&last.text)));
        }
        self.printer.tell(object(fields));
    }

    fn look(&self, said: &Value) {
        let id = said.get("job").and_then(Value::as_str).unwrap_or("");
        let mut fields = vec![
            ("type", text("log")),
            ("id", said.get("id").cloned().unwrap_or(Value::Null)),
        ];
        match self.shell.printed(id, asked(said, "from")) {
            Ok(piece) => fields.extend([
                ("first", number(piece.first)),
                ("from", number(piece.from)),
                ("end", number(piece.end)),
                ("text", text(&piece.text)),
            ]),
            Err(why) => fields.push(("error", text(&why))),
        }
        self.printer.tell(object(fields));
    }

    fn heard(&self, said: &Value) {
        let word = |name: &str| said.get(name).and_then(Value::as_str).unwrap_or("");
        match word("type") {
            "look" => self.look(said),
            "tell" => self.printer.say_to(word("thread"), word("text")),
            _ if !word("thread").is_empty() => self.printer.halt(word("thread")),
            _ => {
                let _ = self.shell.stop(word("job"));
            }
        }
    }

    pub fn watch(&self) {
        let mut known: BTreeMap<String, bool> = BTreeMap::new();
        while !self.inbox.over() {
            if let Some(said) = self.inbox.beside(EVERY) {
                self.heard(&said);
                self.inbox.dealt();
            }
            for job in self.shell.jobs() {
                let ended = job.exit.is_some();
                if known.insert(job.id.clone(), ended) != Some(ended) {
                    self.job(&job);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;
