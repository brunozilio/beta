use super::Engine;
use crate::log::Log;
use crate::spend::Call;
use runtime::{Reply, held};
use sdk::price::day;
use sdk::{Refusal, Usage};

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
            self.spent(part, model, &reply.usage);
        }
    }

    fn spent(&self, part: &str, model: &str, usage: &Usage) {
        let at = self.host.clock.now_ms();
        let pricing = || self.provider.pricing().cost(model, &day(at), usage);
        let call = Call {
            part: part.to_string(),
            model: format!("{}:{model}", self.provider.info().id),
            at,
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
}
