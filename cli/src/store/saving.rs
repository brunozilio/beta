use super::JsonFiles;
use crate::metrics::{dropped, dropped_json};
use sdk::Message;
use sdk::hook::{Agents, Event, Hook, HookCtx, HookResult};
use std::sync::{Mutex, PoisonError};

const APPENDED: &str = "MessagesAppended";
const REWRITTEN: &str = "ConversationRewritten";

struct Saving {
    home: String,
    event: &'static str,
    mended: Mutex<String>,
}

pub fn saving(home: &str) -> Vec<Box<dyn Hook>> {
    let made = |event| -> Box<dyn Hook> {
        Box::new(Saving {
            home: home.to_string(),
            event,
            mended: Mutex::new(String::new()),
        })
    };
    vec![made(APPENDED), made(REWRITTEN)]
}

fn counted(store: &JsonFiles, id: &str, messages: &[Message], now: i64) {
    let Ok(old) = store.load(id) else {
        return;
    };
    for (at, seen) in dropped(&old, messages, &store.ends(id, &old), now) {
        let _ = store.spend(id, &dropped_json(at, &seen));
    }
}

fn saved(store: &JsonFiles, id: &str, event: &Event, now: i64) -> Result<(), String> {
    match event {
        Event::MessagesAppended { messages } => store.append(id, messages),
        Event::ConversationRewritten { messages, .. } => {
            counted(store, id, messages, now);
            store.rewrite(id, messages)
        }
        _ => Ok(()),
    }
}

impl Saving {
    fn mend(&self, store: &JsonFiles, id: &str) {
        let mut mended = self.mended.lock().unwrap_or_else(PoisonError::into_inner);
        if *mended != id {
            let _ = store.mend(id);
            *mended = id.to_string();
        }
    }
}

impl Hook for Saving {
    fn name(&self) -> &str {
        match self.event {
            APPENDED => "conversation_appended",
            _ => "conversation_rewritten",
        }
    }

    fn event(&self) -> &str {
        self.event
    }

    fn agents(&self) -> Agents {
        Agents::Main
    }

    fn run(&self, ctx: &HookCtx, event: &Event) -> Result<HookResult, String> {
        let store = JsonFiles {
            files: ctx.tools.files,
            home: self.home.clone(),
        };
        if self.event == APPENDED {
            self.mend(&store, ctx.session);
        }
        match saved(&store, ctx.session, event, ctx.tools.clock.now_ms()) {
            Ok(()) => Ok(HookResult::default()),
            Err(problem) => Ok(HookResult::block(format!(
                "the conversation could not be saved: {problem}"
            ))),
        }
    }
}

#[cfg(test)]
mod tests;
