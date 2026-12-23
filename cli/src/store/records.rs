use super::JsonFiles;
use crate::metrics::{RECORD, Turn, turn_from};
use json::Value;
use sdk::Message;
use sdk::spend::{Call, Spend, Spent, call_from};
use sdk::transcript::message_json;

const PLACE: &str = "place";
const ROOT: &str = "root";
const FOLDER: &str = "folder";
const PATH: &str = "path";

#[derive(Debug, Clone, PartialEq)]
pub struct Tally {
    pub after: usize,
    pub spent: Spent,
    pub took: u64,
}

pub(crate) fn text<'v>(value: &'v Value, key: &str) -> &'v str {
    value.get(key).and_then(Value::as_str).unwrap_or_default()
}

fn record(kind: &str, key: &str, value: &str) -> Value {
    Value::Object(vec![
        (RECORD.to_string(), Value::String(kind.to_string())),
        (key.to_string(), Value::String(value.to_string())),
    ])
}

pub fn fingerprint(message: &Message) -> String {
    let text = message_json(message).to_json();
    let hash = text.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
    });
    format!("{hash:016x}")
}

impl JsonFiles<'_> {
    pub fn calls(&self, id: &str) -> Vec<Call> {
        let lines = self.spending(id);
        let calls = lines.iter().filter(|line| line.get(RECORD).is_none());
        calls.map(call_from).collect()
    }

    pub fn records(&self, id: &str) -> Vec<Value> {
        let mut lines = self.spending(id);
        lines.retain(|line| line.get(RECORD).is_some());
        lines
    }

    pub fn place(&self, id: &str, root: &str) -> Result<(), String> {
        if self.placed(id).as_deref() == Some(root) {
            return Ok(());
        }
        self.spend(id, &record(PLACE, ROOT, root))
    }

    pub fn placed(&self, id: &str) -> Option<String> {
        let records = self.records(id);
        let place = records
            .iter()
            .rev()
            .find(|each| text(each, RECORD) == PLACE)?;
        Some(text(place, ROOT).to_string())
    }

    pub fn widened(&self, id: &str, folder: &str) -> Result<(), String> {
        if self.folders(id).iter().any(|kept| kept == folder) {
            return Ok(());
        }
        self.spend(id, &record(FOLDER, PATH, folder))
    }

    pub fn folders(&self, id: &str) -> Vec<String> {
        let records = self.records(id);
        let added = records.iter().filter(|each| text(each, RECORD) == FOLDER);
        added.map(|each| text(each, PATH).to_string()).collect()
    }

    pub fn ends(&self, id: &str, messages: &[Message]) -> Vec<(usize, i64)> {
        let records = self.records(id);
        let turns = records.iter().filter_map(turn_from);
        let ended = |turn: Turn| Some((placed(&turn, messages)? + 1, turn.at));
        let mut ends: Vec<(usize, i64)> = turns.filter_map(ended).collect();
        ends.sort_unstable();
        ends
    }

    pub fn before(&self, id: &str, messages: &[Message], since: i64) -> usize {
        let ends = self.ends(id, messages).into_iter();
        let older = ends.filter(|(_, at)| *at < since);
        older.map(|(end, _)| end).max().unwrap_or(0)
    }

    pub fn tallies(&self, id: &str, messages: &[Message]) -> Vec<Tally> {
        let spend = Spend::new(self.calls(id));
        let mut kept: Vec<Tally> = Vec::new();
        for turn in self.records(id).iter().filter_map(turn_from) {
            let Some(after) = placed(&turn, messages) else {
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

#[cfg(test)]
mod tests;
