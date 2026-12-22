use super::{Account, Engine};
use runtime::{Answered, Reply, held};
use sdk::price::day;
use sdk::spend::Call;
use sdk::{Refusal, Turn, Usage};

impl Engine<'_> {
    pub(crate) fn called(
        &self,
        (part, account): (&str, &Account),
        turn: &Turn,
        ask: impl FnOnce() -> Answered,
    ) -> Result<(Reply, Call), Refusal> {
        let started = self.host.clock.now_ms();
        let answered = ask();
        self.chat((part, account), started, turn, &answered);
        let reply = answered.reply?;
        let call = self.spent((part, account), &turn.model, started, &reply.usage);
        Ok((reply, call))
    }

    pub(crate) fn metered(
        &self,
        (part, account): (&str, &Account),
        started_ms: i64,
        turn: &Turn,
        answered: &Answered,
    ) -> Option<Call> {
        self.chat((part, account), started_ms, turn, answered);
        let reply = answered.reply.as_ref().ok()?;
        Some(self.spent((part, account), &turn.model, started_ms, &reply.usage))
    }

    pub(crate) fn priced(&self, account: &Account, model: &str, usage: &Usage) -> Option<f64> {
        let at = self.host.clock.now_ms();
        let pricing = || account.provider().pricing().cost(model, &day(at), usage);
        usage.credits.is_none().then(pricing).flatten()
    }

    fn spent(
        &self,
        (part, account): (&str, &Account),
        model: &str,
        started_ms: i64,
        usage: &Usage,
    ) -> Call {
        let at = self.host.clock.now_ms();
        let took = u64::try_from(at.saturating_sub(started_ms)).unwrap_or(0);
        let call = Call {
            part: part.to_string(),
            model: format!("{}:{model}", account.id()),
            at,
            took,
            usage: usage.clone(),
            cost: self.priced(account, model, usage),
            task: crate::dispatch::task(self.task),
        };
        held(self.spend).record(call.clone());
        call
    }
}
