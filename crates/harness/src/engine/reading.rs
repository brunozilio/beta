use super::Engine;
use runtime::held;
use sdk::Reading;

#[derive(Debug, Clone, Copy, Default)]
pub struct Begun {
    pub at_ms: i64,
    pub from: usize,
    pub window: u64,
}

impl Engine<'_> {
    pub(crate) fn reading(&self, part: &str) -> Reading {
        let spend = held(self.spend);
        let total = spend.total();
        let made = spend.made(self.begun.from, part);
        let usage = made.last().map(|call| &call.usage);
        let context = usage.map_or(0, |usage| {
            let counted = [usage.input, usage.cache_read, usage.cache_write];
            counted.iter().map(|each| each.unwrap_or(0)).sum()
        });
        let now = self.host.clock.now_ms();
        Reading {
            turn: made.len() as u64,
            context,
            window: (self.begun.window > 0).then_some(self.begun.window),
            input: total.prompt(),
            cached: total.cache_read,
            output: total.output,
            cost: total.cost,
            credits: total.credits,
            elapsed_ms: u64::try_from(now.saturating_sub(self.begun.at_ms)).unwrap_or(0),
        }
    }
}
