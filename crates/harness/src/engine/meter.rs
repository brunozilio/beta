use super::Engine;
use crate::log::Log;
use crate::metrics::{Helped, Seen, helped_json};
use crate::spend::Call;
use runtime::{Reply, held};
use sdk::price::day;
use sdk::{Message, Refusal, Usage};

impl Engine<'_> {
    pub(crate) fn called(
        &self,
        part: &str,
        model: &str,
        ask: impl FnOnce() -> Result<Reply, Refusal>,
    ) -> Result<Reply, Refusal> {
        let started = self.host.clock.now_ms();
        let reply = ask();
        self.metered(part, model, started, reply.as_ref());
        reply
    }

    pub(crate) fn metered(
        &self,
        part: &str,
        model: &str,
        started_ms: i64,
        reply: Result<&Reply, &Refusal>,
    ) {
        self.chat(part, model, started_ms, reply);
        if let Ok(reply) = reply {
            self.spent(part, model, started_ms, &reply.usage);
        }
    }

    fn spent(&self, part: &str, model: &str, started_ms: i64, usage: &Usage) {
        let at = self.host.clock.now_ms();
        let took = u64::try_from(at.saturating_sub(started_ms)).unwrap_or(0);
        let pricing = || self.provider.pricing().cost(model, &day(at), usage);
        let call = Call {
            part: part.to_string(),
            model: format!("{}:{model}", self.provider.info().id),
            at,
            took,
            usage: usage.clone(),
            cost: usage.credits.is_none().then(pricing).flatten(),
            task: self.parts.task(),
        };
        let log = Log {
            store: self.host.store,
        };
        let _ = log.spent(self.conversation, &call);
        held(self.spend).record(call);
    }

    pub(super) fn helped(&self, agent: &str, messages: &[Message]) {
        let helped = Helped {
            at: self.host.clock.now_ms(),
            agent: agent.to_string(),
            seen: Seen::read(messages),
        };
        let log = Log {
            store: self.host.store,
        };
        let _ = log.note(self.conversation, &helped_json(&helped));
    }
}
