use super::Session;
use crate::metrics::{Turn, turn_from};
use crate::spend::Spent;
use runtime::held;
use sdk::Message;
use sdk::transcript::message_json;

#[derive(Debug, Clone, PartialEq)]
pub struct Tally {
    pub after: usize,
    pub spent: Spent,
    pub took: u64,
}

impl Session<'_> {
    pub fn tallies(&self) -> Vec<Tally> {
        let records = self.log().records(&self.id);
        let spend = held(&self.spend);
        let mut kept: Vec<Tally> = Vec::new();
        for turn in records.iter().filter_map(turn_from) {
            let Some(after) = placed(&turn, &self.messages) else {
                continue;
            };
            let began = turn
                .at
                .saturating_sub(i64::try_from(turn.took).unwrap_or(0));
            kept.retain(|each| each.after != after);
            kept.push(Tally {
                after,
                spent: spend.between(began, turn.at),
                took: turn.took,
            });
        }
        kept.sort_by_key(|each| each.after);
        kept
    }
}

fn placed(turn: &Turn, messages: &[Message]) -> Option<usize> {
    let ended = turn.ended.as_ref()?;
    let after = usize::try_from(ended.messages).ok()?.checked_sub(1)?;
    let last = messages.get(after)?;
    (fingerprint(last) == ended.last).then_some(after)
}

pub(super) fn fingerprint(message: &Message) -> String {
    let text = message_json(message).to_json();
    let hash = text.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
    });
    format!("{hash:016x}")
}
