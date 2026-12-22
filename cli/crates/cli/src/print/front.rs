use super::args::Format;
use super::inbox::Inbox;
use super::talk::{self, Said};
use super::thought::Thought;
use crate::trail::Trail;
use builtin::modes::Always;
use commands::Picture;
use json::Value;
use sdk::front::Request;
use sdk::{Answer, Front, Question, Show};
use std::io::{IsTerminal, Write};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};

const LONGEST_TEXT: usize = 4_000;

pub fn object(fields: Vec<(&str, Value)>) -> Value {
    let owned = fields
        .into_iter()
        .map(|(key, value)| (key.to_string(), value));
    Value::Object(owned.collect())
}

pub fn text(value: &str) -> Value {
    Value::String(value.to_string())
}

fn short(value: &str) -> Value {
    text(&value.chars().take(LONGEST_TEXT).collect::<String>())
}

struct Printed<W> {
    out: W,
    said: String,
    thought: Thought,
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
}

impl<W: Write + Send> Printer<W> {
    pub fn new(out: W, format: Format) -> Self {
        Printer {
            format,
            terminal: std::io::stdout().is_terminal(),
            printed: Mutex::new(Printed {
                out,
                said: String::new(),
                thought: Thought::default(),
                tools: Vec::new(),
            }),
            inbox: None,
            asked: AtomicU64::new(0),
            mode: OnceLock::new(),
            trail: OnceLock::new(),
            always: OnceLock::new(),
            pictures: Mutex::default(),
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
            Format::Text if self.terminal => ui::safe::text(answer.trim_end()),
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

    fn thought(&self, printed: &mut Printed<W>, piece: Option<&str>) {
        let (said, last) = match piece {
            Some(piece) => (printed.thought.push(piece), false),
            None => (printed.thought.close(), true),
        };
        if let Some(said) = said {
            let mut fields = vec![("type", text("thinking")), ("text", text(&said))];
            fields.extend(last.then_some(("last", Value::Bool(true))));
            self.emit(printed, object(fields));
        }
    }

    fn flush(&self, printed: &mut Printed<W>) {
        self.thought(printed, None);
        self.spoken(printed);
    }

    fn spoken(&self, printed: &mut Printed<W>) {
        let said = std::mem::take(&mut printed.said);
        if !said.trim().is_empty() {
            let event = object(vec![("type", text("text")), ("text", text(&said))]);
            self.emit(printed, event);
        }
    }

    fn count(printed: &mut Printed<W>, tool: &str) {
        match printed.tools.iter_mut().find(|(name, _)| name == tool) {
            Some((_, count)) => *count += 1,
            None => printed.tools.push((tool.to_string(), 1)),
        }
    }
}

fn event(show: &Show) -> Option<Value> {
    let fields = match show {
        Show::Call { id, name, args, .. } => vec![
            ("type", text("tool_use")),
            ("id", text(id)),
            ("name", text(name)),
            ("input", (*args).clone()),
        ],
        Show::Result {
            id,
            name,
            ok,
            text: said,
            ..
        } => vec![
            ("type", text("tool_result")),
            ("id", text(id)),
            ("name", text(name)),
            ("ok", Value::Bool(*ok)),
            ("text", short(said)),
        ],
        Show::Note(said) => vec![("type", text("note")), ("text", short(said))],
        Show::AgentStart {
            id, agent, label, ..
        } => vec![
            ("type", text("agent_start")),
            ("id", text(id)),
            ("agent", text(agent)),
            ("label", text(label)),
        ],
        Show::AgentDone {
            id, ok, text: said, ..
        } => vec![
            ("type", text("agent_done")),
            ("id", text(id)),
            ("ok", Value::Bool(*ok)),
            ("text", short(said)),
        ],
        _ => return None,
    };
    Some(object(fields))
}

impl<W: Write + Send> Front for Printer<W> {
    fn show(&self, show: &Show) {
        let mut printed = self.held();
        match show {
            Show::Thinking(piece) => {
                self.spoken(&mut printed);
                return self.thought(&mut printed, Some(piece));
            }
            Show::Text(said) => {
                self.thought(&mut printed, None);
                return printed.said.push_str(said);
            }
            Show::Call { name, .. } => Self::count(&mut printed, name),
            Show::AgentStep { tool, .. } => Self::count(&mut printed, tool),
            _ => {}
        }
        self.flush(&mut printed);
        if let Some(event) = event(show) {
            self.emit(&mut printed, event);
        }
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
