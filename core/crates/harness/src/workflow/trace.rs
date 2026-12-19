use json::Value;
use sdk::workflow::{Clock, Diff, Mark, Outcome, Random, Span, Tracer, Work};

pub(crate) struct Parent {
    pub(crate) trace: String,
    pub(crate) span: String,
}

pub(crate) struct Spanned<'a> {
    tracer: &'a dyn Tracer,
    pub(crate) trace: String,
    pub(crate) id: String,
    parent: String,
    call: &'static str,
    start: i64,
    pub(crate) workflow: String,
    pub(crate) version: u32,
    marks: Vec<Mark>,
}

pub(crate) struct Attempt<'s> {
    pub(crate) id: String,
    pub(crate) node: &'s str,
    pub(crate) visit: u32,
    pub(crate) attempt: u32,
    pub(crate) key: &'s str,
    pub(crate) start: i64,
    pub(crate) end: i64,
}

impl<'a> Spanned<'a> {
    pub(crate) fn open(
        tracer: &'a dyn Tracer,
        random: &dyn Random,
        clock: &dyn Clock,
        call: &'static str,
        parent: Option<&Parent>,
    ) -> Self {
        let (trace, parent) = match parent {
            Some(parent) => (parent.trace.clone(), parent.span.clone()),
            None => (trace_id(random), String::new()),
        };
        Spanned {
            tracer,
            trace,
            id: span_id(random),
            parent,
            call,
            start: clock.now_ms(),
            workflow: String::new(),
            version: 0,
            marks: Vec::new(),
        }
    }

    pub(crate) fn parent(&self) -> Parent {
        Parent {
            trace: self.trace.clone(),
            span: self.id.clone(),
        }
    }

    pub(crate) fn mark(&mut self, at_ms: i64, from: &str, to: &str, diff: &Diff) {
        let paths =
            |list: &[String]| Value::Array(list.iter().cloned().map(Value::String).collect());
        self.marks.push(Mark {
            at_ms,
            name: "transition".to_string(),
            attributes: vec![
                (
                    "workflow.transition.from".to_string(),
                    Value::String(from.to_string()),
                ),
                (
                    "workflow.transition.to".to_string(),
                    Value::String(to.to_string()),
                ),
                ("workflow.state.added".to_string(), paths(&diff.added)),
                ("workflow.state.removed".to_string(), paths(&diff.removed)),
                ("workflow.state.changed".to_string(), paths(&diff.changed)),
            ],
        });
    }

    pub(crate) fn step(
        &self,
        run: &str,
        attempt: Attempt,
        result: Result<(), &sdk::workflow::Failure>,
    ) {
        let (outcome, error) = match result {
            Ok(()) => ("completed".to_string(), None),
            Err(failure) => (failure.kind.clone(), Some(failure.message.clone())),
        };
        self.tracer.record(Span {
            trace: self.trace.clone(),
            id: attempt.id,
            parent: self.id.clone(),
            run: run.to_string(),
            workflow: self.workflow.clone(),
            version: self.version,
            work: Work::Step {
                node: attempt.node.to_string(),
                visit: attempt.visit,
                attempt: attempt.attempt,
                key: attempt.key.to_string(),
                outcome,
            },
            marks: Vec::new(),
            start_ms: attempt.start,
            end_ms: attempt.end,
            error,
        });
    }

    pub(crate) fn close(self, run: &str, end_ms: i64, result: &Result<Outcome, String>) {
        let (outcome, error) = match result {
            Ok(Outcome::Completed(_)) => ("completed", None),
            Ok(Outcome::Failed(failure)) => ("failed", Some(failure.message.clone())),
            Ok(Outcome::Cancelled) => ("cancelled", None),
            Ok(Outcome::Parked { .. }) => ("parked", None),
            Err(error) => ("error", Some(error.clone())),
        };
        self.tracer.record(Span {
            trace: self.trace,
            id: self.id,
            parent: self.parent,
            run: run.to_string(),
            workflow: self.workflow,
            version: self.version,
            work: Work::Run {
                call: self.call.to_string(),
                outcome: outcome.to_string(),
            },
            marks: self.marks,
            start_ms: self.start,
            end_ms,
            error,
        });
    }
}

pub(crate) fn trace_id(random: &dyn Random) -> String {
    random
        .uuid()
        .chars()
        .filter(char::is_ascii_hexdigit)
        .collect()
}

pub(crate) fn span_id(random: &dyn Random) -> String {
    trace_id(random).chars().take(16).collect()
}

#[cfg(test)]
mod tests;
