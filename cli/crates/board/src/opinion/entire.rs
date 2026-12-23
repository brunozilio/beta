use crate::card::Card;
use crate::flow::Flow;
use crate::opinion::checked::{self, Checked};
use crate::opinion::{KEY, LEFT, Reading, is_reading};
use crate::tally;
use crate::threads::Changed;
use crate::value::{figure, set, within};

const PART: &str = "part";

impl Flow {
    fn turns_to(&self, id: &str, reading: &Reading, at: usize) -> bool {
        if at == 0 {
            return true;
        }
        let part = |card: &mut Card| {
            let reads = is_reading(card, &reading.id);
            if let Some(held) = within(&mut card.0, KEY).filter(|_| reads) {
                set(held, PART, figure(at as u64 + 1));
            }
            reads
        };
        self.store.change(id, part) == Some(true)
    }

    pub(super) fn read_all(
        &self,
        id: &str,
        reading: &Reading,
        lines: &[Changed],
    ) -> (Result<Checked, String>, f64) {
        let mut whole = Checked::default();
        let mut cost = 0.0;
        for at in 0..reading.parts.len() {
            if !self.turns_to(id, reading, at) {
                return (Err(LEFT.to_string()), cost);
            }
            let (answer, result) = self.read(id, reading, at);
            cost += tally::cost(result.as_ref());
            if let Some(result) = &result {
                self.store
                    .changed((id, false), |card| tally::kept(card, result));
            }
            match answer.and_then(|answer| checked::read(&answer, lines)) {
                Ok(found) => whole.join(found),
                Err(why) => return (Err(why), cost),
            }
        }
        (Ok(whole), cost)
    }
}
