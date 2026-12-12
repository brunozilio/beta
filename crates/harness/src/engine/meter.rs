use super::Engine;
use crate::log::Log;
use crate::metrics::{Helped, Seen, helped_json};
use crate::spend::Call;
use runtime::{Reply, held};
use sdk::price::day;
use sdk::{Message, Refusal, Turn, Usage};

impl Engine<'_> {
    pub(crate) fn called(
        &self,
        part: &str,
        turn: &Turn,
        ask: impl FnOnce() -> Result<Reply, Refusal>,
    ) -> Result<Reply, Refusal> {
        let started = self.host.clock.now_ms();
        let reply = ask();
        self.metered(part, started, turn, reply.as_ref());
        reply
    }

    pub(crate) fn metered(
        &self,
        part: &str,
        started_ms: i64,
        turn: &Turn,
        reply: Result<&Reply, &Refusal>,
    ) {
        self.chat(part, started_ms, turn, reply);
        if let Ok(reply) = reply {
            self.spent(part, &turn.model, started_ms, &reply.usage);
        }
    }

    pub(crate) fn priced(&self, model: &str, usage: &Usage) -> Option<f64> {
        let at = self.host.clock.now_ms();
        let pricing = || self.provider.pricing().cost(model, &day(at), usage);
        usage.credits.is_none().then(pricing).flatten()
    }

    fn spent(&self, part: &str, model: &str, started_ms: i64, usage: &Usage) {
        let at = self.host.clock.now_ms();
        let took = u64::try_from(at.saturating_sub(started_ms)).unwrap_or(0);
        let call = Call {
            part: part.to_string(),
            model: format!("{}:{model}", self.provider.info().id),
            at,
            took,
            usage: usage.clone(),
            cost: self.priced(model, usage),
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
