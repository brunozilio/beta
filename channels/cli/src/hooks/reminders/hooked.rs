use super::held;
use json::Value;
use sdk::hook::{Agents, Event, Hook, HookCtx, HookResult, Update, Work};
use sdk::{Past, Reading, Reminder};
use std::sync::{Arc, Mutex};

pub const START: &str = "SessionStart";
pub const PROMPT: &str = "UserPromptSubmit";
pub const SYSTEM: &str = "SystemPrompt";
pub const AFTER: &str = "PostToolUse";
pub const STEP: &str = "StepEnd";
pub const STOP: &str = "Stop";
pub const IDLE: &str = "Idle";

const SWITCHES: &str = "reminders";

pub struct Reminded {
    pub reminder: Box<dyn Reminder>,
    pub hooks: Vec<Box<dyn Hook>>,
}

#[derive(Clone)]
pub struct Settings(Arc<Mutex<Value>>);

impl Default for Settings {
    fn default() -> Self {
        Settings(Arc::new(Mutex::new(Value::Null)))
    }
}

impl Settings {
    pub fn set(&self, config: &Value) {
        *held(&self.0) = config.clone();
    }

    pub fn get(&self, key: &str) -> Option<Value> {
        held(&self.0).get(key).cloned()
    }

    fn reminded(&self, name: &str) -> bool {
        match self.get(SWITCHES) {
            Some(Value::Bool(false)) => false,
            Some(Value::Object(fields)) => !fields
                .iter()
                .any(|(key, value)| key == name && *value == Value::Bool(false)),
            _ => true,
        }
    }
}

#[derive(Clone, Default)]
pub struct Task(Arc<Mutex<Option<String>>>);

impl Task {
    pub fn set(&self, task: Option<String>) {
        *held(&self.0) = task;
    }

    pub fn get(&self) -> Option<String> {
        held(&self.0).clone()
    }
}

struct Switch {
    name: &'static str,
    settings: Settings,
    task: Option<Task>,
}

impl Reminder for Switch {
    fn name(&self) -> &'static str {
        self.name
    }

    fn configure(&self, config: &Value) {
        self.settings.set(config);
    }

    fn task(&self) -> Option<String> {
        self.task.as_ref().and_then(Task::get)
    }
}

type Answer<T> = fn(&T, &HookCtx, &Event) -> Option<HookResult>;

struct On<T> {
    name: &'static str,
    event: &'static str,
    agents: Agents,
    state: Arc<T>,
    settings: Settings,
    answer: Answer<T>,
}

impl<T: Send + Sync> Hook for On<T> {
    fn name(&self) -> &str {
        self.name
    }

    fn event(&self) -> &str {
        self.event
    }

    fn agents(&self) -> Agents {
        self.agents
    }

    fn run(&self, ctx: &HookCtx, event: &Event) -> Result<HookResult, String> {
        if self.event != START && !self.settings.reminded(self.name) {
            return Ok(HookResult::default());
        }
        Ok((self.answer)(&self.state, ctx, event).unwrap_or_default())
    }
}

pub struct Group<T> {
    name: &'static str,
    state: Arc<T>,
    settings: Settings,
    task: Option<Task>,
    hooks: Vec<Box<dyn Hook>>,
}

impl<T: Send + Sync + 'static> Group<T> {
    pub fn new(name: &'static str, state: T) -> Group<T> {
        Group::sharing(name, state, Settings::default())
    }

    pub fn sharing(name: &'static str, state: T, settings: Settings) -> Group<T> {
        Group {
            name,
            state: Arc::new(state),
            settings,
            task: None,
            hooks: Vec::new(),
        }
    }

    pub fn tasked(mut self, task: Task) -> Group<T> {
        self.task = Some(task);
        self
    }

    pub fn on(self, event: &'static str, answer: Answer<T>) -> Group<T> {
        self.hooked(event, Agents::All, answer)
    }

    pub fn main(self, event: &'static str, answer: Answer<T>) -> Group<T> {
        self.hooked(event, Agents::Main, answer)
    }

    fn hooked(mut self, event: &'static str, agents: Agents, answer: Answer<T>) -> Group<T> {
        self.hooks.push(Box::new(On {
            name: self.name,
            event,
            agents,
            state: Arc::clone(&self.state),
            settings: self.settings.clone(),
            answer,
        }));
        self
    }

    pub fn done(self) -> Reminded {
        let switch = Switch {
            name: self.name,
            settings: self.settings,
            task: self.task,
        };
        Reminded {
            reminder: Box::new(switch),
            hooks: self.hooks,
        }
    }
}

pub type Split = (Vec<Box<dyn Reminder>>, Vec<Box<dyn Hook>>);

pub fn split(all: Vec<Reminded>) -> Split {
    let mut reminders = Vec::new();
    let mut hooks = Vec::new();
    for each in all {
        reminders.push(each.reminder);
        hooks.extend(each.hooks);
    }
    (reminders, hooks)
}

pub fn context(text: Option<String>) -> Option<HookResult> {
    text.map(HookResult::context)
}

pub fn appended(event: &Event, text: Option<String>) -> Option<HookResult> {
    let (Event::SystemPrompt { system }, Some(text)) = (event, text) else {
        return None;
    };
    Some(HookResult::update(Update::System(format!(
        "{system}\n\n{text}"
    ))))
}

pub fn sent_back(text: Option<String>) -> Option<HookResult> {
    text.map(HookResult::block)
}

pub fn woken(text: Option<String>) -> Option<HookResult> {
    text.map(|text| HookResult {
        run: vec![Work::Message(text)],
        ..HookResult::default()
    })
}

pub fn first(ctx: &HookCtx) -> bool {
    ctx.core.messages().is_empty()
}

pub fn done<'e>(event: &'e Event) -> Option<(&'e Past, &'e str)> {
    match event {
        Event::PostToolUse { past, text } => Some((past, text)),
        _ => None,
    }
}

pub fn answer<'e>(event: &'e Event) -> Option<&'e str> {
    match event {
        Event::Stop { answer } => Some(answer),
        _ => None,
    }
}

pub fn reading<'e>(event: &'e Event) -> Option<&'e Reading> {
    match event {
        Event::StepEnd { reading } => Some(reading),
        _ => None,
    }
}

#[cfg(test)]
mod tests;
