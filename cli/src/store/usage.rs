use super::records::fingerprint;
use super::{JsonFiles, Personal, Source, kept};
use crate::hooks::limit::TURNS;
use crate::metrics::{Ended, Helped, Seen, Stop, Turn, Use, helped_json, turn_json, use_json};
use json::Value;
use sdk::hook::{Agents, By, Ending, Event, Hook, HookCtx, HookResult};
use sdk::ports::Files;
use sdk::spend::{Call, Spend, call_json};
use std::sync::{Mutex, PoisonError};

const EVENTS: [&str; 6] = [
    "MessagesAppended",
    "PostModelCall",
    "PostToolUse",
    "SubagentStop",
    "FolderAdded",
    "TurnEnd",
];
const MAIN: &str = "main";
const FROM: &str = "from";
const BY: &str = "by";
const PROVIDERS: &str = "providers";

impl Source {
    pub fn name(self) -> &'static str {
        match self {
            Source::Own => "own",
            Source::Server => "server",
        }
    }
}

pub fn whose(
    (files, home): (&dyn Files, &str),
    person: Option<&Personal>,
    model: &str,
) -> Option<Source> {
    let Some(person) = person else {
        return Some(Source::Server);
    };
    let provider = model.split(':').next().unwrap_or_default();
    person.store(files, home).source(PROVIDERS, provider).ok()
}

struct Usage {
    home: String,
    person: Option<Personal>,
    event: &'static str,
    placed: Mutex<String>,
}

pub fn usage(home: &str, person: Option<&Personal>) -> Vec<Box<dyn Hook>> {
    let made = |event| -> Box<dyn Hook> {
        Box::new(Usage {
            home: home.to_string(),
            person: person.cloned(),
            event,
            placed: Mutex::new(String::new()),
        })
    };
    EVENTS.into_iter().map(made).collect()
}

fn stop(outcome: &Ending, limit: &str) -> Stop {
    match outcome {
        Ending::Failed(_) => Stop::Error,
        Ending::Cancelled => Stop::Cancelled,
        Ending::Answered(text) if *text == limit => Stop::Limit,
        Ending::Answered(text) => Stop::said(text),
    }
}

struct Closing<'e> {
    outcome: &'e Ending<'e>,
    began_ms: i64,
    asked: u64,
    first_edit_ms: Option<i64>,
    calls: &'e [Call],
}

impl Usage {
    fn whose(&self, files: &dyn Files, model: &str) -> Option<Source> {
        whose((files, &self.home), self.person.as_ref(), model)
    }

    fn told(&self, files: &dyn Files, call: &Call) -> Value {
        let mut line = call_json(call);
        let Value::Object(fields) = &mut line else {
            return line;
        };
        let mut say = |name: &str, value: &str| {
            fields.push((name.to_string(), Value::String(value.to_string())));
        };
        if let Some(source) = self.whose(files, &call.model) {
            say(FROM, source.name());
        }
        if let Some(person) = self.person.as_ref().filter(|person| !person.id.is_empty()) {
            say(BY, &person.id);
        }
        line
    }

    fn turn(&self, ctx: &HookCtx, ended: &Closing) -> Turn {
        let now = ctx.tools.clock.now_ms();
        let since = |at: i64| u64::try_from(at.saturating_sub(ended.began_ms)).unwrap_or(0);
        let messages = ctx.core.messages();
        let main = ended.calls.iter().filter(|call| call.part == MAIN);
        Turn {
            at: now,
            took: since(now),
            stop: stop(ended.outcome, TURNS),
            steps: main.count() as u64,
            asked: ended.asked,
            planned: ended.first_edit_ms.map(since),
            cost: Spend::new(ended.calls.to_vec()).total().cost,
            ended: messages.last().map(|last| Ended {
                messages: messages.len() as u64,
                last: fingerprint(last),
            }),
        }
    }

    fn begun(&self, ctx: &HookCtx, store: &JsonFiles) -> Result<(), String> {
        let mut placed = self.placed.lock().unwrap_or_else(PoisonError::into_inner);
        if !ctx.main || *placed == ctx.session {
            return Ok(());
        }
        store.place(ctx.session, ctx.root)?;
        *placed = ctx.session.to_string();
        Ok(())
    }

    fn ended(&self, ctx: &HookCtx, store: &JsonFiles, ended: &Closing) -> Result<(), String> {
        let _ = store.place(ctx.session, ctx.root);
        store.spend(ctx.session, &turn_json(&self.turn(ctx, ended)))
    }

    fn noted(&self, ctx: &HookCtx, store: &JsonFiles, event: &Event) -> Result<(), String> {
        let id = ctx.session;
        match event {
            Event::PostModelCall { call, .. } => store.spend(id, &self.told(ctx.tools.files, call)),
            Event::PostToolUse { past, .. } => {
                if ctx.main && matches!(ctx.by, By::Hook { .. }) {
                    return Ok(());
                }
                store.spend(id, &use_json(&Use::of(past, ctx.tools.clock.now_ms())))
            }
            Event::SubagentStop {
                agent, messages, ..
            } => {
                let helped = Helped {
                    at: ctx.tools.clock.now_ms(),
                    agent: agent.to_string(),
                    seen: Seen::read(messages),
                };
                store.spend(id, &helped_json(&helped))
            }
            Event::MessagesAppended { .. } => self.begun(ctx, store),
            Event::FolderAdded { folder } => store.widened(id, folder),
            Event::TurnEnd {
                outcome,
                began_ms,
                asked,
                first_edit_ms,
                calls,
            } => {
                let ended = Closing {
                    outcome,
                    began_ms: *began_ms,
                    asked: *asked,
                    first_edit_ms: *first_edit_ms,
                    calls,
                };
                self.ended(ctx, store, &ended)
            }
            _ => Ok(()),
        }
    }
}

impl Hook for Usage {
    fn name(&self) -> &str {
        "usage"
    }

    fn event(&self) -> &str {
        self.event
    }

    fn agents(&self) -> Agents {
        Agents::All
    }

    fn run(&self, ctx: &HookCtx, event: &Event) -> Result<HookResult, String> {
        let store = kept(ctx.tools.files, &self.home);
        let _ = self.noted(ctx, &store, event);
        Ok(HookResult::default())
    }
}

#[cfg(test)]
mod tests;
