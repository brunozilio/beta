use crate::ask::Answered;
use crate::batch::outcomes;
use crate::call::Call;
use crate::run::{Control, Job, Ran};
use json::Value;
use sdk::{Attempt, Calls, Decision, Message, Output, Past, Tool, Turn};
use std::cell::{Cell, RefCell};

const ITSELF: &str = "a script cannot start another script; call the tools it needs directly";

pub(crate) struct Nested<'n, 'j> {
    job: &'n Job<'j>,
    control: RefCell<Noting<'n>>,
    caller: &'n str,
    made: Cell<usize>,
}

struct Noting<'n> {
    inner: &'n mut dyn Control,
    notes: Vec<String>,
}

impl Control for Noting<'_> {
    fn rewrite(&mut self, attempt: &Attempt) -> Option<Value> {
        self.inner.rewrite(attempt)
    }

    fn result(&mut self, past: &Past, text: &str) -> Option<String> {
        self.inner.result(past, text)
    }

    fn groups(&mut self, calls: &[Attempt]) -> Option<Vec<Vec<usize>>> {
        self.inner.groups(calls)
    }

    fn judge(&mut self, attempt: &Attempt) -> Decision {
        self.inner.judge(attempt)
    }

    fn always(&mut self, tool: &str) {
        self.inner.always(tool);
    }

    fn after(&mut self, past: Past, text: &str) -> Option<String> {
        let note = self.inner.after(past, text)?;
        if !self.notes.contains(&note) {
            self.notes.push(note);
        }
        None
    }

    fn stopping(&mut self, text: &str) -> Option<String> {
        self.inner.stopping(text)
    }

    fn turn(&mut self, made: usize) -> Result<(), String> {
        self.inner.turn(made)
    }

    fn calling(&mut self, messages: &[Message]) {
        self.inner.calling(messages);
    }

    fn stepped(&mut self, messages: &[Message]) {
        self.inner.stepped(messages);
    }

    fn closing(&mut self) -> Option<String> {
        self.inner.closing()
    }

    fn spent(&mut self, started_ms: i64, turn: &Turn, answered: &Answered) {
        self.inner.spent(started_ms, turn, answered);
    }

    fn ran(&mut self, ran: &Ran) {
        self.inner.ran(ran);
    }
}

impl<'n, 'j> Nested<'n, 'j> {
    pub(crate) fn new(job: &'n Job<'j>, control: &'n mut dyn Control, caller: &'n str) -> Self {
        Nested {
            job,
            control: RefCell::new(Noting {
                inner: control,
                notes: Vec::new(),
            }),
            caller,
            made: Cell::new(0),
        }
    }

    pub(crate) fn noted(self, outcome: Result<Output, String>) -> Result<Output, String> {
        let notes = self.control.into_inner().notes;
        if notes.is_empty() {
            return outcome;
        }
        let joined = |text: String| format!("{text}\n\n{}", notes.join("\n\n"));
        match outcome {
            Ok(output) => Ok(Output {
                text: joined(output.text),
                images: output.images,
            }),
            Err(text) => Err(joined(text)),
        }
    }

    fn numbered(&self, name: &str, input: &Value) -> Call {
        let made = self.made.get() + 1;
        self.made.set(made);
        Call {
            id: format!("{}-{made}", self.caller),
            name: name.to_string(),
            input: self
                .job
                .fitted(name, input)
                .unwrap_or_else(|| input.clone()),
        }
    }
}

impl Calls for Nested<'_, '_> {
    fn tools(&self) -> Vec<&dyn Tool> {
        let all = self.job.tools.iter().copied();
        all.filter(|tool| tool.name() != self.caller).collect()
    }

    fn call(&self, calls: &[(String, Value)]) -> Vec<Result<Output, String>> {
        let allowed = calls.iter().filter(|(name, _)| name != self.caller);
        let listed: Vec<Call> = allowed
            .map(|(name, input)| self.numbered(name, input))
            .collect();
        let mut control = self.control.borrow_mut();
        let mut ran = outcomes(self.job, &listed, &mut *control, true).into_iter();
        calls
            .iter()
            .map(|(name, _)| match name == self.caller {
                true => Err(ITSELF.to_string()),
                false => ran.next().unwrap_or_else(|| Err(ITSELF.to_string())),
            })
            .collect()
    }
}
