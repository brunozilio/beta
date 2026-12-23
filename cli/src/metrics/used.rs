use super::fields::{object, string, text};
use super::helper::Helped;
use super::transcript::Seen;
use super::turn::{RECORD, Turn};
use json::Value;
use sdk::{Message, Past};
use std::cmp::Reverse;

const USE: &str = "use";
const SKILL: &str = "Skill";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Use {
    pub at: i64,
    pub tool: String,
    pub skill: Option<String>,
}

impl Use {
    pub fn of(past: &Past, at: i64) -> Use {
        let loaded = past.ok && past.tool == SKILL;
        let args = loaded.then(|| json::parse(&past.args).ok()).flatten();
        Use {
            at,
            tool: past.tool.clone(),
            skill: args.map(|args| text(&args, "skill").to_string()),
        }
    }
}

pub fn use_json(used: &Use) -> Value {
    let mut fields = vec![
        (RECORD, string(USE)),
        ("at", Value::Number(used.at as f64)),
        ("tool", string(&used.tool)),
    ];
    fields.extend(used.skill.iter().map(|skill| ("skill", string(skill))));
    object(fields)
}

pub fn use_from(value: &Value) -> Option<Use> {
    if text(value, RECORD) != USE {
        return None;
    }
    let skill = value.get("skill").and_then(Value::as_str);
    Some(Use {
        at: value.get("at").and_then(Value::as_f64).unwrap_or(0.0) as i64,
        tool: text(value, "tool").to_string(),
        skill: skill.map(str::to_string),
    })
}

pub struct History<'h> {
    pub began: i64,
    pub messages: &'h [Message],
    pub turns: &'h [Turn],
    pub helped: &'h [Helped],
    pub uses: &'h [Use],
}

impl History<'_> {
    pub fn used(&self, since: i64) -> Seen {
        let mut seen = Seen::default();
        let first = self.uses.iter().map(|used| used.at).min();
        let unrecorded = |at: i64| at >= since && first.is_none_or(|first| at < first);
        for (at, messages) in self.dated() {
            if unrecorded(at) {
                seen.resources(Seen::read(messages));
            }
        }
        for done in self.helped.iter().filter(|done| unrecorded(done.at)) {
            seen.resources(done.seen.clone());
        }
        for used in self.uses.iter().filter(|used| used.at >= since) {
            seen.resources(Seen {
                tools: vec![(used.tool.clone(), 1)],
                skills: used.skill.iter().map(|name| (name.clone(), 1)).collect(),
                ..Seen::default()
            });
        }
        seen
    }

    fn dated(&self) -> Vec<(i64, &[Message])> {
        let place = |turn: &Turn| Some((turn.place(self.messages)?, turn.at));
        let mut ends: Vec<(usize, i64)> = self.turns.iter().filter_map(place).collect();
        ends.sort_by_key(|(last, at)| (*last, Reverse(*at)));
        ends.dedup_by_key(|(last, _)| *last);
        let (mut start, mut known) = (0, self.began);
        let mut dated = Vec::new();
        for (last, at) in ends {
            dated.push((at, &self.messages[start..=last]));
            (start, known) = (last + 1, at);
        }
        if self.uses.is_empty() {
            dated.push((known, &self.messages[start..]));
        }
        dated
    }
}

#[cfg(test)]
mod tests;
