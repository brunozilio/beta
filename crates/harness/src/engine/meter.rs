use super::Engine;
use runtime::{Answered, Reply, held};
use sdk::price::day;
use sdk::spend::Call;
use sdk::{Refusal, Turn, Usage};

impl Engine<'_> {
    pub(crate) fn called(
        &self,
        part: &str,
        turn: &Turn,
        ask: impl FnOnce() -> Answered,
    ) -> Result<(Reply, Call), Refusal> {
        let started = self.host.clock.now_ms();
        let answered = ask();
        self.chat(part, started, turn, &answered);
        let reply = answered.reply?;
        let call = self.spent(part, &turn.model, started, &reply.usage);
        Ok((reply, call))
    }

    pub(crate) fn metered(
        &self,
        part: &str,
        started_ms: i64,
        turn: &Turn,
        answered: &Answered,
    ) -> Option<Call> {
        self.chat(part, started_ms, turn, answered);
        let reply = answered.reply.as_ref().ok()?;
        Some(self.spent(part, &turn.model, started_ms, &reply.usage))
    }

    pub(crate) fn priced(&self, model: &str, usage: &Usage) -> Option<f64> {
        let at = self.host.clock.now_ms();
        let pricing = || self.provider.pricing().cost(model, &day(at), usage);
        usage.credits.is_none().then(pricing).flatten()
    }

    fn spent(&self, part: &str, model: &str, started_ms: i64, usage: &Usage) -> Call {
        let at = self.host.clock.now_ms();
        let took = u64::try_from(at.saturating_sub(started_ms)).unwrap_or(0);
        let call = Call {
            part: part.to_string(),
            model: format!("{}:{model}", self.provider.info().id),
            at,
            took,
            usage: usage.clone(),
            cost: self.priced(model, usage),
            task: crate::dispatch::task(self.metadata),
        };
        held(self.spend).record(call.clone());
        call
    }
}
