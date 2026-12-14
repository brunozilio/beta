use super::held;
use super::switches::{REMINDERS, reminded};
use json::Value;
use sdk::hook::{Agents, Event, Hook, HookCtx, HookResult, Update, Work};
use sdk::{Past, Reading};
use std::sync::{Arc, Mutex};

pub const START: &str = "SessionStart";
pub const PROMPT: &str = "UserPromptSubmit";
pub const SYSTEM: &str = "SystemPrompt";
pub const AFTER: &str = "PostToolUse";
pub const STEP: &str = "StepEnd";
pub const STOP: &str = "Stop";
pub const IDLE: &str = "Idle";
pub const SAVED: &str = "SettingsSaved";

const TASK: &str = "task";

pub struct Reminded {
    pub name: &'static str,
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
        reminded(self.get(REMINDERS).as_ref(), name)
    }
}

pub fn task(ctx: &HookCtx) -> Option<String> {
    let metadata = held(ctx.metadata);
    let task = metadata.get(TASK).and_then(Value::as_str);
    task.map(str::to_string)
}

pub fn set_task(ctx: &HookCtx, task: Option<String>) {
    ctx.core.set_task(task.as_deref());
    let mut metadata = held(ctx.metadata);
    let mut fields = match &*metadata {
        Value::Object(fields) => fields.clone(),
        _ => Vec::new(),
    };
    fields.retain(|(key, _)| key != TASK);
    fields.extend(task.map(|task| (TASK.to_string(), Value::String(task))));
    *metadata = Value::Object(fields);
}

struct Configured(&'static str, Settings);

impl Hook for Configured {
    fn name(&self) -> &str {
        self.0
    }

    fn event(&self) -> &str {
        SAVED
    }

    fn run(&self, _ctx: &HookCtx, event: &Event) -> Result<HookResult, String> {
        if let Event::SettingsSaved { config, .. } = event {
            self.1.set(config);
        }
        Ok(HookResult::default())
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
            hooks: Vec::new(),
        }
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

    pub fn done(mut self) -> Reminded {
        let configured = Configured(self.name, self.settings);
        self.hooks.push(Box::new(configured));
        Reminded {
            name: self.name,
            hooks: self.hooks,
        }
    }
}

pub fn split(all: Vec<Reminded>) -> Vec<Box<dyn Hook>> {
    all.into_iter().flat_map(|each| each.hooks).collect()
}

pub fn context(text: Option<String>) -> Option<HookResult> {
    text.map(HookResult::context)
}

pub fn appended(event: &Event, text: Option<String>) -> Option<HookResult> {
    let (Event::SystemPrompt { system, .. }, Some(text)) = (event, text) else {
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
