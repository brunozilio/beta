use crate::workflow::notes;
use json::Value;
use sdk::workflow::hook::{Event, covers};
use sdk::workflow::{Failure, Hook, HookCtx, HookResult, Update};

#[derive(Debug, Clone, PartialEq)]
pub struct Dispatched {
    pub event: Event,
    pub block: Option<String>,
    pub notes: Vec<String>,
}

impl Dispatched {
    pub fn value(self) -> Option<Value> {
        match self.event {
            Event::RunStart { input } | Event::PreStep { input, .. } => Some(input),
            Event::PostStep { output } => Some(output),
            _ => None,
        }
    }

    pub fn failure(self) -> Option<Failure> {
        match self.event {
            Event::StepError { failure } => Some(failure),
            _ => None,
        }
    }
}

pub fn dispatch(hooks: &[Box<dyn Hook>], ctx: &HookCtx, event: Event) -> Dispatched {
    let mut dispatched = Dispatched {
        event,
        block: None,
        notes: Vec::new(),
    };
    for hook in hooks {
        if !covers(hook.as_ref(), &dispatched.event, ctx.node) {
            continue;
        }
        let answer = hook.run(ctx, &dispatched.event);
        if dispatched.answered(hook.name(), answer) {
            break;
        }
    }
    dispatched
}

impl Dispatched {
    fn answered(&mut self, hook: &str, answer: Result<HookResult, String>) -> bool {
        let name = self.event.name().to_string();
        let result = match answer {
            Ok(result) => result,
            Err(error) => {
                let note = notes::hook_failed(&name, hook, &error);
                if matches!(self.event, Event::PreStep { .. }) {
                    self.block = Some(note);
                    return true;
                }
                self.notes.push(note);
                return false;
            }
        };
        self.notes.extend(result.notes);
        if let Some(update) = result.update {
            let current = std::mem::replace(&mut self.event, Event::Resumed { at: 0 });
            self.event = updated(current, update).unwrap_or_else(|kept| {
                self.notes.push(notes::update_ignored(&name, hook));
                kept
            });
        }
        self.block = result.block;
        self.block.is_some()
    }
}

pub(crate) fn listens(hooks: &[Box<dyn Hook>], event: &str, node: Option<&str>) -> bool {
    hooks.iter().any(|hook| {
        hook.event() == event
            && match (hook.steps(), node) {
                (None, _) => true,
                (Some(steps), Some(node)) => steps.contains(&node),
                (Some(_), None) => false,
            }
    })
}

fn updated(event: Event, update: Update) -> Result<Event, Event> {
    match (event, update) {
        (Event::RunStart { .. }, Update::Input(input)) => Ok(Event::RunStart { input }),
        (Event::PreStep { state, .. }, Update::Input(input)) => Ok(Event::PreStep { input, state }),
        (Event::PostStep { .. }, Update::Output(output)) => Ok(Event::PostStep { output }),
        (Event::StepError { .. }, Update::Failure(failure)) => Ok(Event::StepError { failure }),
        (event, _) => Err(event),
    }
}

#[cfg(test)]
mod tests;
