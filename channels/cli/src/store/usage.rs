use super::records::fingerprint;
use super::{JsonFiles, kept};
use crate::metrics::{Ended, Helped, Seen, Stop, Turn, helped_json, turn_json};
use sdk::hook::{Agents, Ending, Event, Hook, HookCtx, HookResult};
use sdk::spend::{Call, Spend, call_json};
use std::sync::{Arc, Mutex, PoisonError};

const EVENTS: [&str; 4] = ["PostModelCall", "SubagentStop", "FolderAdded", "TurnEnd"];
const MAIN: &str = "main";

struct Usage {
    home: String,
    event: &'static str,
    limit: &'static str,
    folders: Arc<Mutex<Vec<String>>>,
}

pub fn usage(home: &str, limit: &'static str) -> Vec<Box<dyn Hook>> {
    let folders = Arc::new(Mutex::new(Vec::new()));
    let made = |event| -> Box<dyn Hook> {
        Box::new(Usage {
            home: home.to_string(),
            event,
            limit,
            folders: Arc::clone(&folders),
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
    fn turn(&self, ctx: &HookCtx, ended: &Closing) -> Turn {
        let now = ctx.tools.clock.now_ms();
        let since = |at: i64| u64::try_from(at.saturating_sub(ended.began_ms)).unwrap_or(0);
        let messages = ctx.core.messages();
        let main = ended.calls.iter().filter(|call| call.part == MAIN);
        Turn {
            at: now,
            took: since(now),
            stop: stop(ended.outcome, self.limit),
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

    fn ended(&self, ctx: &HookCtx, store: &JsonFiles, ended: &Closing) -> Result<(), String> {
        let _ = store.place(ctx.session, ctx.root);
        let folders = self
            .folders
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        for folder in &folders {
            let _ = store.widened(ctx.session, folder);
        }
        store.spend(ctx.session, &turn_json(&self.turn(ctx, ended)))
    }

    fn noted(&self, ctx: &HookCtx, store: &JsonFiles, event: &Event) -> Result<(), String> {
        let id = ctx.session;
        match event {
            Event::PostModelCall { call, .. } => store.spend(id, &call_json(call)),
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
            Event::FolderAdded { folder } => {
                let mut folders = self.folders.lock().unwrap_or_else(PoisonError::into_inner);
                if !folders.iter().any(|kept| kept == folder) {
                    folders.push(folder.to_string());
                }
                drop(folders);
                store.widened(id, folder)
            }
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
