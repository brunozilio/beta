use super::args::Format;
use super::inbox::Inbox;
use super::named::Names;
use super::steering::Steering;
use super::talk::{self, Said};
use super::voice::Voice;
use crate::trail::Trail;
use builtin::modes::Always;
use commands::Picture;
use json::Value;
use sdk::front::Request;
use sdk::{Answer, Front, Question, Show};
use std::collections::HashMap;
use std::io::{IsTerminal, Write};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};

pub fn object(fields: Vec<(&str, Value)>) -> Value {
    let owned = fields
        .into_iter()
        .map(|(key, value)| (key.to_string(), value));
    Value::Object(owned.collect())
}

pub fn text(value: &str) -> Value {
    Value::String(value.to_string())
}

fn threaded(mut event: Value, id: &str) -> Value {
    if let Value::Object(fields) = &mut event {
        fields.push(("thread".to_string(), text(id)));
    }
    event
}

struct Printed<W> {
    out: W,
    voice: Voice,
    threads: HashMap<String, Voice>,
    tools: Vec<(String, u64)>,
}

pub struct Printer<W: Write + Send> {
    format: Format,
    terminal: bool,
    printed: Mutex<Printed<W>>,
    inbox: Option<Inbox>,
    asked: AtomicU64,
    mode: OnceLock<Arc<AtomicUsize>>,
    trail: OnceLock<Arc<Trail>>,
    always: OnceLock<Always>,
    pictures: Mutex<Vec<Picture>>,
    names: Names,
    steering: Steering,
}

impl<W: Write + Send> Printer<W> {
    pub fn new(out: W, format: Format) -> Self {
        Printer {
            format,
            terminal: std::io::stdout().is_terminal(),
            printed: Mutex::new(Printed {
                out,
                voice: Voice::default(),
                threads: HashMap::new(),
                tools: Vec::new(),
            }),
            inbox: None,
            asked: AtomicU64::new(0),
            mode: OnceLock::new(),
            trail: OnceLock::new(),
            always: OnceLock::new(),
            pictures: Mutex::default(),
            names: Names::default(),
            steering: Steering::default(),
        }
    }

    pub fn talking(self, inbox: Inbox) -> Self {
        Printer {
            inbox: Some(inbox),
            ..self
        }
    }

    pub fn shown(&self, pictures: Vec<Picture>) {
        *self.held_pictures() = pictures;
    }

    pub(super) fn held_pictures(&self) -> MutexGuard<'_, Vec<Picture>> {
        self.pictures.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn inbox(&self) -> Option<&Inbox> {
        self.inbox.as_ref()
    }

    pub fn follow(&self, mode: Arc<AtomicUsize>) {
        let _ = self.mode.set(mode);
    }

    pub fn trailed(&self, trail: &Arc<Trail>) {
        if let Some(inbox) = self.inbox() {
            inbox.trailed(Arc::clone(trail));
        }
        let _ = self.trail.set(Arc::clone(trail));
    }

    pub fn trail(&self) -> Option<&Arc<Trail>> {
        self.trail.get()
    }

    pub fn remember_in(&self, always: Always) {
        let _ = self.always.set(always);
    }

    pub fn tell(&self, event: Value) {
        let mut printed = self.held();
        self.flush(&mut printed);
        self.emit(&mut printed, event);
    }

    pub fn tell_aside(&self, event: Value) {
        self.emit(&mut self.held(), event);
    }

    pub fn named(&self, job: &str) -> Option<String> {
        self.names.of(job)
    }

    fn held(&self) -> MutexGuard<'_, Printed<W>> {
        self.printed.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn tools(&self) -> Vec<(String, u64)> {
        self.held().tools.clone()
    }

    pub fn begin(&self) {
        self.held().tools.clear();
    }

    pub fn finish(&self, answer: &str, result: Value) {
        let mut printed = self.held();
        self.flush(&mut printed);
        let line = match self.format {
            Format::Text if self.terminal => toolbox::ansi::harmless(answer.trim_end()),
            Format::Text => answer.trim_end().to_string(),
            Format::Jsonl => result.to_json(),
        };
        let _ = writeln!(printed.out, "{line}");
        let _ = printed.out.flush();
    }

    fn emit(&self, printed: &mut Printed<W>, event: Value) {
        if self.format == Format::Jsonl {
            let _ = writeln!(printed.out, "{}", event.to_json());
            let _ = printed.out.flush();
        }
    }

    fn flush(&self, printed: &mut Printed<W>) {
        for event in printed.voice.flush() {
            self.emit(printed, event);
        }
    }

    fn silenced(&self, printed: &mut Printed<W>, id: &str) {
        let voice = printed.threads.remove(id);
        for event in voice.unwrap_or_default().flush() {
            self.emit(printed, threaded(event, id));
        }
    }

    fn told_later(&self, thread: &str) {
        let Some(inbox) = &self.inbox else {
            return;
        };
        for said in self.steering.ended(thread) {
            inbox.carry(thread, &said);
        }
    }

    pub fn tell_agent(&self, thread: &str, said: &str) {
        if !self.steering.tell(thread, said)
            && let Some(inbox) = &self.inbox
        {
            inbox.carry(thread, said);
        }
    }

    pub fn stop_agent(&self, thread: &str) {
        self.steering.stop(thread);
    }

    fn count(printed: &mut Printed<W>, tool: &str) {
        match printed.tools.iter_mut().find(|(name, _)| name == tool) {
            Some((_, count)) => *count += 1,
            None => printed.tools.push((tool.to_string(), 1)),
        }
    }
}

impl<W: Write + Send> Front for Printer<W> {
    fn show(&self, show: &Show) {
        self.names.show(show);
        if let Show::AgentStart { id, .. } = show {
            self.steering.begun(id);
        }
        let mut printed = self.held();
        if let Show::Call { name: tool, .. } | Show::AgentStep { tool, .. } = show {
            Self::count(&mut printed, tool);
        }
        if let Show::AgentDone { id, .. } = show {
            self.silenced(&mut printed, id);
        }
        for event in printed.voice.hear(show) {
            self.emit(&mut printed, event);
        }
        drop(printed);
        if let Show::AgentDone { id, .. } = show {
            self.told_later(id);
        }
    }

    fn within(&self, id: &str, show: &Show) {
        self.names.show(show);
        let mut printed = self.held();
        let voice = printed.threads.entry(id.to_string()).or_default();
        for event in voice.hear(show) {
            self.emit(&mut printed, threaded(event, id));
        }
    }

    fn stopped(&self, id: &str) -> bool {
        self.steering.stopped(id)
    }

    fn heard(&self, id: &str) -> Option<String> {
        self.steering.heard(id)
    }

    fn approve(&self, request: &Request) -> Answer {
        let Some(inbox) = &self.inbox else {
            return Answer::No;
        };
        let answer = talk::approve(self, inbox, request);
        if let Some(trail) = self.trail() {
            trail.approved(request, answer);
        }
        answer
    }

    fn ask(&self, questions: &[Question]) -> Option<Vec<Vec<String>>> {
        let answer = talk::ask(self, self.inbox.as_ref()?, questions);
        if let Some(trail) = self.trail() {
            trail.answered(questions, answer.as_ref());
        }
        answer
    }

    fn cancelled(&self) -> bool {
        self.inbox.as_ref().is_some_and(Inbox::interrupted)
    }

    fn attended(&self) -> bool {
        self.inbox.is_some()
    }
}

impl<W: Write + Send> Said for Printer<W> {
    fn remember(&self, tool: &str) {
        if let Some(trail) = self.trail() {
            trail.always(tool);
        }
        if let Some(always) = self.always.get() {
            always.remember(tool);
        }
    }

    fn say(&self, event: Value) {
        self.tell(event);
    }

    fn number(&self) -> u64 {
        self.asked.fetch_add(1, Ordering::SeqCst) + 1
    }

    fn moved(&self, mode: &str) {
        if let (Some(index), Ok(at)) = (self.mode.get(), builtin::modes::named(mode)) {
            index.store(at, Ordering::SeqCst);
        }
    }
}

#[cfg(test)]
mod tests;
