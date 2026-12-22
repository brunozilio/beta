use crate::card::EFFORTS;
use crate::reviewing::OFF;
use crate::value::{object, set, string, text};
use json::Value;

pub const TIERS: [&str; 3] = ["execute", "review", "small"];
const REVIEW: &str = "review";
const PARTS: [&str; 2] = ["model", "effort"];

fn entry(model: &str, effort: &str) -> Option<Value> {
    let given = PARTS.into_iter().zip([model, effort]);
    let fields: Vec<(&str, Value)> = given
        .filter(|(_, value)| !value.is_empty())
        .map(|(name, value)| (name, string(value)))
        .collect();
    (!fields.is_empty()).then(|| object(fields))
}

fn gathered(each: impl Fn(&str) -> Option<Value>) -> Value {
    let found = TIERS
        .into_iter()
        .filter_map(|tier| Some((tier, each(tier)?)));
    object(found.collect())
}

pub fn read(given: &Value, known: impl Fn(&str) -> bool) -> Value {
    gathered(|tier| {
        let wanted = given.get(tier)?;
        let model = Some(text(wanted, "model"))
            .filter(|model| known(model) || (tier == REVIEW && *model == OFF));
        let effort = Some(text(wanted, "effort")).filter(|effort| EFFORTS.contains(effort));
        entry(model.unwrap_or(""), effort.unwrap_or(""))
    })
}

pub fn kept(config: &Value) -> Value {
    gathered(|tier| {
        let part = |part: &str| text(config, &format!("{tier}_{part}"));
        entry(part("model"), part("effort"))
    })
}

pub fn laid(over: &Value, under: &mut Value) {
    for tier in TIERS {
        let Some(given) = over.get(tier) else {
            continue;
        };
        let mut both = under.get(tier).cloned().unwrap_or(object(Vec::new()));
        for part in PARTS {
            if let Some(value) = given.get(part) {
                set(&mut both, part, value.clone());
            }
        }
        set(under, tier, both);
    }
}

pub fn settings(tiers: &Value) -> Vec<String> {
    let named = TIERS
        .into_iter()
        .filter_map(|tier| Some((tier, tiers.get(tier)?)));
    let lines = named.flat_map(|(tier, chosen)| {
        let given = PARTS.map(|part| (part, text(chosen, part)));
        let off = move |value: &str| tier == REVIEW && value == OFF;
        let given = given.into_iter();
        let given = given.filter(move |(_, value)| !value.is_empty() && !off(value));
        given.map(move |(part, value)| format!("{tier}_{part}={value}"))
    });
    lines.collect()
}

#[cfg(test)]
mod tests;
