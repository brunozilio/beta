use crate::engine::Engine;
use crate::session::Host;
use runtime::{Outcome, Reply, held};
use sdk::ports::{Clock, Random};
use sdk::{Refusal, Span, Tracer, Work};
use std::sync::Mutex;

const TRACE_ID: usize = 32;
const SPAN_ID: usize = 16;
const TOOL_ERROR: &str = "tool_error";

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Scope {
    pub trace: String,
    pub span: String,
}

#[derive(Debug, Clone, Default)]
pub struct Opened {
    pub scope: Scope,
    parent: String,
    start_ms: i64,
}

#[derive(Default)]
pub struct Trail {
    message: Scope,
    agents: Mutex<Vec<(String, Scope)>>,
}

impl Trail {
    pub fn new(message: Scope) -> Self {
        Trail {
            message,
            agents: Mutex::new(Vec::new()),
        }
    }

    fn parent(&self, who: &str) -> Scope {
        let agents = held(&self.agents);
        let found = agents.iter().find(|(each, _)| each == who);
        found.map_or_else(|| self.message.clone(), |(_, scope)| scope.clone())
    }
}

pub struct Trace<'a> {
    tracer: Option<&'a dyn Tracer>,
    clock: &'a dyn Clock,
    random: &'a dyn Random,
    conversation: &'a str,
    task: Option<String>,
}

fn hex(random: &dyn Random, length: usize) -> String {
    let digits: Vec<char> = random
        .uuid()
        .chars()
        .filter(char::is_ascii_hexdigit)
        .collect();
    let skip = digits.len().saturating_sub(length);
    digits[skip..].iter().collect()
}

pub fn failed(done: &Result<Outcome, Refusal>) -> Option<String> {
    let refusal = done.as_ref().err()?;
    Some(refusal.kind.as_str().to_string())
}

fn chat(provider: &str, model: &str, reply: Result<&Reply, &Refusal>) -> (Work, Option<String>) {
    let answered = reply.ok();
    let work = Work::Chat {
        provider: provider.to_string(),
        model: model.to_string(),
        input: answered.map_or(0, |reply| reply.input),
        output: answered.map_or(0, |reply| reply.output),
        usage: Box::new(
            answered
                .map(|reply| reply.usage.clone())
                .unwrap_or_default(),
        ),
        finish: answered.map(|reply| reply.stop.as_str().to_string()),
    };
    let error = reply.err().map(|refusal| refusal.kind.as_str().to_string());
    (work, error)
}

impl<'a> Trace<'a> {
    pub fn new(host: &'a Host<'a>, conversation: &'a str) -> Self {
        Trace {
            tracer: host.tracer,
            clock: host.clock,
            random: host.random,
            conversation,
            task: None,
        }
    }

    pub fn on(self, task: Option<String>) -> Self {
        Trace { task, ..self }
    }

    pub fn open(&self, parent: &Scope) -> Opened {
        self.opened_at(parent, self.clock.now_ms())
    }

    fn opened_at(&self, parent: &Scope, start_ms: i64) -> Opened {
        if self.tracer.is_none() {
            return Opened::default();
        }
        let trace = match parent.trace.as_str() {
            "" => hex(self.random, TRACE_ID),
            known => known.to_string(),
        };
        Opened {
            scope: Scope {
                trace,
                span: hex(self.random, SPAN_ID),
            },
            parent: parent.span.clone(),
            start_ms,
        }
    }

    pub fn close(&self, opened: Opened, work: Work, error: Option<String>) {
        let Some(tracer) = self.tracer else {
            return;
        };
        tracer.record(Span {
            trace: opened.scope.trace,
            id: opened.scope.span,
            parent: opened.parent,
            conversation: self.conversation.to_string(),
            task: self.task.clone(),
            work,
            start_ms: opened.start_ms,
            end_ms: self.clock.now_ms(),
            error,
        });
    }

    pub fn export(&self) -> Option<String> {
        self.tracer.and_then(|tracer| tracer.export().err())
    }
}

impl Engine<'_> {
    fn trace(&self) -> Trace<'_> {
        Trace::new(self.host, self.conversation).on(self.parts.task())
    }

    pub(crate) fn chat(
        &self,
        who: &str,
        model: &str,
        started_ms: i64,
        reply: Result<&Reply, &Refusal>,
    ) {
        let trace = self.trace();
        let (work, error) = chat(self.provider.info().id, model, reply);
        let opened = trace.opened_at(&self.trail.parent(who), started_ms);
        trace.close(opened, work, error);
    }

    pub(crate) fn tool(&self, who: &str, name: &str, ok: bool, started_ms: i64) {
        let trace = self.trace();
        let work = Work::Tool {
            name: name.to_string(),
        };
        let error = (!ok).then(|| TOOL_ERROR.to_string());
        let opened = trace.opened_at(&self.trail.parent(who), started_ms);
        trace.close(opened, work, error);
    }

    pub(crate) fn invoked(
        &self,
        who: &str,
        agent: &str,
        work: impl FnOnce() -> Result<Outcome, Refusal>,
    ) -> Result<Outcome, Refusal> {
        let trace = self.trace();
        let opened = trace.open(&self.trail.message);
        held(&self.trail.agents).push((who.to_string(), opened.scope.clone()));
        let done = work();
        held(&self.trail.agents).retain(|(each, _)| each != who);
        let name = agent.to_string();
        trace.close(opened, Work::Agent { name }, failed(&done));
        done
    }
}
