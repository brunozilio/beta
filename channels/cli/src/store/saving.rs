use super::JsonFiles;
use sdk::Message;
use sdk::hook::{Agents, Event, Hook, HookCtx, HookResult};

const APPENDED: &str = "MessagesAppended";
const REWRITTEN: &str = "ConversationRewritten";

struct Saving {
    home: String,
    event: &'static str,
}

pub fn saving(home: &str) -> Vec<Box<dyn Hook>> {
    let made = |event| -> Box<dyn Hook> {
        Box::new(Saving {
            home: home.to_string(),
            event,
        })
    };
    vec![made(APPENDED), made(REWRITTEN)]
}

fn saved(store: &JsonFiles, id: &str, event: &Event) -> Result<(), String> {
    let write = |messages: &[Message], whole: bool| match whole {
        true => store.rewrite(id, messages),
        false => store.append(id, messages),
    };
    match event {
        Event::MessagesAppended { messages } => write(messages, false),
        Event::ConversationRewritten { messages, .. } => write(messages, true),
        _ => Ok(()),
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
        match saved(&store, ctx.session, event) {
            Ok(()) => Ok(HookResult::default()),
            Err(problem) => Ok(HookResult::block(format!(
                "the conversation could not be saved: {problem}"
            ))),
        }
    }
}
