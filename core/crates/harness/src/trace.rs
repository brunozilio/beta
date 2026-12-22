use crate::engine::{Account, Engine};
use crate::session::Host;
use runtime::{Answered, Outcome, Ran, Reply, held};
use sdk::ports::{Clock, Random};
use sdk::{Content, Refusal, Retry, Role, Span, Tracer, Turn, Work};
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
    instructed: Mutex<Vec<String>>,
}

impl Trail {
    pub fn new(message: Scope) -> Self {
        Trail {
            message,
            agents: Mutex::new(Vec::new()),
            instructed: Mutex::new(Vec::new()),
        }
    }

    fn first_for(&self, who: &str) -> bool {
        let mut instructed = held(&self.instructed);
        let first = !instructed.iter().any(|each| each == who);
        if first {
            instructed.push(who.to_string());
        }
        first
    }

    pub(crate) fn parent(&self, who: &str) -> Scope {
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

struct Asked<'r> {
    provider: &'r str,
    turn: &'r Turn,
    reply: Result<&'r Reply, &'r Refusal>,
    retries: &'r [Retry],
    cost: Option<f64>,
}

fn chat(asked: &Asked) -> (Work, Option<String>) {
    let answered = asked.reply.ok();
    let work = Work::Chat {
        provider: asked.provider.to_string(),
        model: asked.turn.model.clone(),
        served: answered.and_then(|reply| reply.served.clone()),
        input: answered.map_or(0, |reply| reply.input),
        output: answered.map_or(0, |reply| reply.output),
        usage: Box::new(
            answered
                .map(|reply| reply.usage.clone())
                .unwrap_or_default(),
        ),
        finish: answered.map(|reply| reply.stop.as_str().to_string()),
        max_tokens: asked.turn.max_tokens,
        effort: asked.turn.effort.clone(),
        cost: asked.cost,
        refusal: asked.reply.err().map(|refusal| refusal.message.clone()),
        retries: asked.retries.to_vec(),
    };
    let error = asked
        .reply
        .err()
        .map(|refusal| refusal.kind.as_str().to_string());
    (work, error)
}

fn exchanged(turn: &Turn, reply: Result<&Reply, &Refusal>, first: bool) -> Content {
    let replied = turn
        .messages
        .iter()
        .rposition(|message| message.role == Role::Assistant);
    let new = replied.map_or(0, |at| at + 1);
    Content::Chat {
        system: first.then(|| turn.system.clone()),
        messages: turn.messages[new..].to_vec(),
        reply: reply.map(|reply| reply.blocks.clone()).unwrap_or_default(),
    }
}

fn answered(prompt: &str, done: &Result<Outcome, Refusal>) -> Content {
    let answer = match done {
        Ok(outcome) => outcome.text.clone(),
        Err(refusal) => refusal.message.clone(),
    };
    Content::Agent {
        prompt: prompt.to_string(),
        answer,
    }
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

    fn traced(&self) -> bool {
        self.tracer.is_some()
    }

    pub fn close(
        &self,
        opened: Opened,
        work: Work,
        error: Option<String>,
        content: Option<Content>,
    ) {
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
            content: content.map(Box::new),
            start_ms: opened.start_ms,
            end_ms: self.clock.now_ms(),
            error,
        });
    }

    pub fn export(&self) -> Option<String> {
        self.tracer.and_then(|tracer| tracer.export().err())
    }

    pub fn agent(&self, opened: Opened, name: &str, prompt: &str, done: &Result<Outcome, Refusal>) {
        let content = self.traced().then(|| answered(prompt, done));
        let work = Work::Agent {
            name: name.to_string(),
        };
        self.close(opened, work, failed(done), content);
    }
}

impl Engine<'_> {
    fn trace(&self) -> Trace<'_> {
        Trace::new(self.host, self.conversation).on(crate::dispatch::task(self.task))
    }

    pub(crate) fn chat(
        &self,
        (who, account): (&str, &Account),
        started_ms: i64,
        turn: &Turn,
        answered: &Answered,
    ) {
        let trace = self.trace();
        if trace.tracer.is_none() {
            return;
        }
        let reply = answered.reply.as_ref();
        let cost = reply
            .ok()
            .and_then(|reply| self.priced(account, &turn.model, &reply.usage));
        let asked = Asked {
            provider: account.id(),
            turn,
            reply,
            retries: &answered.retries,
            cost,
        };
        let (work, error) = chat(&asked);
        let content = trace
            .traced()
            .then(|| exchanged(turn, reply, self.trail.first_for(who)));
        let opened = trace.opened_at(&self.trail.parent(who), started_ms);
        trace.close(opened, work, error, content);
    }

    pub(crate) fn tool(&self, who: &str, ran: &Ran) {
        let trace = self.trace();
        let work = Work::Tool {
            name: ran.tool.to_string(),
            call: ran.id.to_string(),
        };
        let error = (!ran.ok).then(|| TOOL_ERROR.to_string());
        let content = trace.traced().then(|| Content::Tool {
            arguments: ran.args.clone(),
            result: ran.text.to_string(),
        });
        let opened = trace.opened_at(&self.trail.parent(who), ran.started_ms);
        trace.close(opened, work, error, content);
    }

    pub(crate) fn invoked(
        &self,
        who: &str,
        (agent, prompt): (&str, &str),
        work: impl FnOnce() -> Result<Outcome, Refusal>,
    ) -> Result<Outcome, Refusal> {
        let trace = self.trace();
        let opened = trace.open(&self.trail.message);
        held(&self.trail.agents).push((who.to_string(), opened.scope.clone()));
        let done = work();
        held(&self.trail.agents).retain(|(each, _)| each != who);
        trace.agent(opened, agent, prompt, &done);
        done
    }
}
