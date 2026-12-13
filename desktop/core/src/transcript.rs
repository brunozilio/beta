use crate::shown::Shown;
use json::Value;
use sdk::front::Task;

const SUMMARY_FIELDS: [&str; 8] = [
    "command",
    "file_path",
    "path",
    "pattern",
    "url",
    "query",
    "description",
    "skill",
];
const SUMMARY_CHARS: usize = 80;

#[derive(Debug, Clone, PartialEq)]
pub struct Call {
    pub name: String,
    pub summary: String,
    pub preview: Option<String>,
    pub outcome: Option<(bool, String)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Agent {
    pub id: String,
    pub agent: String,
    pub label: String,
    pub steps: Vec<String>,
    pub tokens: u64,
    pub outcome: Option<(bool, String)>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Item {
    User(String),
    Text(String),
    Thinking(String),
    Call(Call),
    Note(String),
    Agent(Agent),
}

/// The state of one session as the window draws it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Transcript {
    pub items: Vec<Item>,
    pub tasks: Vec<(String, Task)>,
    pub input: u64,
    pub output: u64,
    pub running: Option<String>,
    /// The skills loaded, in order, with their arguments (`Show::Stage`).
    pub stages: Vec<(String, String)>,
    pub busy: bool,
}

/// The one line that names a call: its most telling argument, cut short.
pub fn summary(name: &str, args: &Value) -> String {
    let found = SUMMARY_FIELDS
        .iter()
        .find_map(|field| args.get(field).and_then(Value::as_str));
    let Some(found) = found else {
        return name.to_string();
    };
    let line = found.lines().next().unwrap_or_default();
    let cut: String = line.chars().take(SUMMARY_CHARS).collect();
    match cut.len() < line.len() {
        true => format!("{name}({cut}…)"),
        false => format!("{name}({cut})"),
    }
}

impl Transcript {
    pub fn said(&mut self, text: &str) {
        self.items.push(Item::User(text.to_string()));
    }

    pub fn apply(&mut self, shown: Shown) {
        match shown {
            Shown::Text(text) => self.stream(text, false),
            Shown::Thinking(text) => self.stream(text, true),
            Shown::Call {
                name,
                args,
                preview,
            } => self.call(name, &args, preview),
            Shown::Result { name, ok, text, .. } => self.result(&name, ok, text),
            Shown::Usage { input, output } => {
                self.input = input;
                self.output += output;
            }
            Shown::Note(text) => self.items.push(Item::Note(text)),
            Shown::Running(text) => self.running = Some(text),
            Shown::Stage { skill, args } => self.stages.push((skill, args)),
            Shown::Tasks(tasks) => self.tasks = tasks,
            Shown::AgentStart { id, agent, label } => self.items.push(Item::Agent(Agent {
                id,
                agent,
                label,
                steps: Vec::new(),
                tokens: 0,
                outcome: None,
            })),
            Shown::AgentStep { id, step, tokens } => self.agent(&id, |agent| {
                agent.steps.push(step);
                agent.tokens = tokens;
            }),
            Shown::AgentText { .. } => {}
            Shown::AgentDone { id, ok, text } => {
                self.agent(&id, |agent| agent.outcome = Some((ok, text)));
            }
        }
    }

    fn stream(&mut self, text: String, thinking: bool) {
        self.running = None;
        match (self.items.last_mut(), thinking) {
            (Some(Item::Text(held)), false) | (Some(Item::Thinking(held)), true) => {
                held.push_str(&text);
            }
            (_, false) => self.items.push(Item::Text(text)),
            (_, true) => self.items.push(Item::Thinking(text)),
        }
    }

    fn call(&mut self, name: String, args: &Value, preview: Option<String>) {
        self.items.push(Item::Call(Call {
            summary: summary(&name, args),
            name,
            preview,
            outcome: None,
        }));
    }

    fn result(&mut self, name: &str, ok: bool, text: String) {
        let open = self.items.iter_mut().rev().find_map(|item| match item {
            Item::Call(call) if call.name == name && call.outcome.is_none() => Some(call),
            _ => None,
        });
        if let Some(call) = open {
            call.outcome = Some((ok, text));
        }
    }

    fn agent(&mut self, id: &str, change: impl FnOnce(&mut Agent)) {
        let found = self.items.iter_mut().rev().find_map(|item| match item {
            Item::Agent(agent) if agent.id == id => Some(agent),
            _ => None,
        });
        if let Some(agent) = found {
            change(agent);
        }
    }

    pub fn agents(&self) -> impl Iterator<Item = &Agent> {
        self.items.iter().filter_map(|item| match item {
            Item::Agent(agent) => Some(agent),
            _ => None,
        })
    }

    pub fn previews(&self) -> impl Iterator<Item = (&str, &str)> {
        self.items.iter().filter_map(|item| match item {
            Item::Call(call) => call
                .preview
                .as_deref()
                .map(|preview| (call.summary.as_str(), preview)),
            _ => None,
        })
    }
}

#[cfg(test)]
mod tests;
