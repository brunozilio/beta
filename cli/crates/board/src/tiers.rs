use crate::card::EFFORTS;
use crate::value::{object, set, string, text};
use json::Value;

pub const EXECUTE: &str = "execute";
pub const REVIEW: &str = "review";
pub const PLAN_SMALL: &str = "plan_small";
pub const BUILD_SMALL: &str = "build_small";
pub const SMALL: &str = "small";
pub const OFF: &str = "off";
const TIERS: [&str; 4] = [EXECUTE, REVIEW, PLAN_SMALL, BUILD_SMALL];
const KEPT: [&str; 5] = [SMALL, EXECUTE, REVIEW, PLAN_SMALL, BUILD_SMALL];
const SMALLS: [&str; 2] = [PLAN_SMALL, BUILD_SMALL];
const PARTS: [&str; 2] = ["model", "effort"];

pub fn entry(model: &str, effort: &str) -> Option<Value> {
    let given = PARTS.into_iter().zip([model, effort]);
    let fields: Vec<(&str, Value)> = given
        .filter(|(_, value)| !value.is_empty())
        .map(|(name, value)| (name, string(value)))
        .collect();
    (!fields.is_empty()).then(|| object(fields))
}

fn gathered(names: &[&'static str], each: impl Fn(&'static str) -> Option<Value>) -> Value {
    let found = names.iter().filter_map(|tier| Some((*tier, each(tier)?)));
    object(found.collect())
}

pub fn part<'a>(tiers: &'a Value, tier: &str, name: &str) -> &'a str {
    tiers.get(tier).map_or("", |chosen| text(chosen, name))
}

pub fn small<'a>(tiers: &'a Value, tier: &str, name: &str) -> &'a str {
    match part(tiers, tier, name) {
        "" => part(tiers, SMALL, name),
        own => own,
    }
}

pub fn split(given: &Value) -> Value {
    gathered(&TIERS, |tier| {
        let own = |name| match SMALLS.contains(&tier) {
            true => small(given, tier, name),
            false => part(given, tier, name),
        };
        entry(own("model"), own("effort"))
    })
}

pub fn read(given: &Value, known: impl Fn(&str) -> bool) -> Value {
    let given = split(given);
    gathered(&TIERS, |tier| {
        let offered = |model: &&str| known(model) || (tier == REVIEW && *model == OFF);
        let model = Some(part(&given, tier, "model")).filter(offered);
        let effort = Some(part(&given, tier, "effort")).filter(|effort| EFFORTS.contains(effort));
        entry(model.unwrap_or(""), effort.unwrap_or(""))
    })
}

pub fn kept(config: &Value) -> Value {
    gathered(&KEPT, |tier| {
        let part = |part: &str| text(config, &format!("{tier}_{part}"));
        entry(part("model"), part("effort"))
    })
}

fn over(under: &mut Value, tier: &str, given: &Value) {
    let mut both = under.get(tier).cloned().unwrap_or(object(Vec::new()));
    for part in PARTS {
        if let Some(value) = given.get(part) {
            set(&mut both, part, value.clone());
        }
    }
    set(under, tier, both);
}

pub fn laid(own: &Value, under: &mut Value) {
    for tier in KEPT {
        let Some(given) = own.get(tier) else {
            continue;
        };
        over(under, tier, given);
        for staged in SMALLS.iter().filter(|_| tier == SMALL) {
            if under.get(staged).is_some() {
                over(under, staged, given);
            }
        }
    }
}

pub fn settings(tier: &str, (model, effort): (&str, &str)) -> Vec<String> {
    let given = PARTS.into_iter().zip([model, effort]);
    let given = given.filter(|(_, value)| !value.is_empty() && *value != OFF);
    given
        .map(|(part, value)| format!("{tier}_{part}={value}"))
        .collect()
}

#[cfg(test)]
mod tests;
