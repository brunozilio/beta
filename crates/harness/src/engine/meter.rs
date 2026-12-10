use super::Engine;
use crate::log::Log;
use crate::spend::Call;
use runtime::held;
use sdk::Usage;
use sdk::price::day;

impl Engine<'_> {
    pub(crate) fn spent(&self, part: &str, model: &str, usage: &Usage) {
        let at = self.host.clock.now_ms();
        let pricing = || self.provider.pricing().cost(model, &day(at), usage);
        let call = Call {
            part: part.to_string(),
            model: format!("{}:{model}", self.provider.info().id),
            at,
            usage: usage.clone(),
            cost: usage.credits.is_none().then(pricing).flatten(),
        };
        let log = Log {
            store: self.host.store,
        };
        let _ = log.spent(self.conversation, &call);
        held(self.spend).record(call);
    }
}
