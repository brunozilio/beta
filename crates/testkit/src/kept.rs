use crate::held;
use sdk::Message;
use sdk::hook::{Agents, Event, Hook, HookCtx, HookResult};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

type Shelved = Arc<Mutex<BTreeMap<String, Vec<Message>>>>;

#[derive(Clone, Default)]
pub struct Kept {
    conversations: Shelved,
}

struct Keeping {
    conversations: Shelved,
    event: &'static str,
}

impl Kept {
    pub fn hooks(&self) -> Vec<Box<dyn Hook>> {
        let made = |event| -> Box<dyn Hook> {
            Box::new(Keeping {
                conversations: Arc::clone(&self.conversations),
                event,
            })
        };
        vec![made("MessagesAppended"), made("ConversationRewritten")]
    }

    pub fn load(&self, id: &str) -> Vec<Message> {
        held(&self.conversations)
            .get(id)
            .cloned()
            .unwrap_or_default()
    }

    pub fn ids(&self) -> Vec<String> {
        held(&self.conversations).keys().cloned().collect()
    }

    pub fn append(&self, id: &str, messages: &[Message]) {
        let mut all = held(&self.conversations);
        all.entry(id.to_string())
            .or_default()
            .extend_from_slice(messages);
    }
}

impl Hook for Keeping {
    fn name(&self) -> &str {
        self.event
    }

    fn event(&self) -> &str {
        self.event
    }

    fn agents(&self) -> Agents {
        Agents::Main
    }

    fn run(&self, ctx: &HookCtx, event: &Event) -> Result<HookResult, String> {
        let mut all = held(&self.conversations);
        match event {
            Event::MessagesAppended { messages } => all
                .entry(ctx.session.to_string())
                .or_default()
                .extend_from_slice(messages),
            Event::ConversationRewritten { messages: [], .. } => {
                all.remove(ctx.session);
            }
            Event::ConversationRewritten { messages, .. } => {
                all.insert(ctx.session.to_string(), messages.to_vec());
            }
            _ => {}
        }
        Ok(HookResult::default())
    }
}
