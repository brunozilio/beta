use crate::card::Card;
use crate::flow::Flow;
use crate::speaking;
use crate::tiers::{self, BUILD_SMALL, EXECUTE, PLAN_SMALL, REVIEW, part};
use crate::value::{object, set, string};
use json::Value;
use sdk::settings::DEFAULT_EFFORT;

const SMALL_EFFORT: &str = "low";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Led {
    pub model: String,
    pub effort: String,
    pub tiers: Vec<String>,
}

pub(crate) fn first<const N: usize>(given: [&str; N]) -> String {
    let found = given.into_iter().find(|each| !each.is_empty());
    found.unwrap_or("").to_string()
}

pub fn built(card: &Card) -> bool {
    !matches!(card.text("column"), "backlog" | "planning")
}

fn agents(tiers: &[String]) -> Vec<&String> {
    let ours = [EXECUTE, tiers::SMALL].map(|tier| format!("{tier}_"));
    let found = tiers.iter();
    let found = found.filter(|line| ours.iter().any(|each| line.starts_with(each)));
    found.collect()
}

pub(crate) fn pinned(card: &mut Card) {
    if built(card) {
        let led = Led::of(card, true);
        let mut now = card.0.get("tiers").cloned().unwrap_or(object(Vec::new()));
        if let Some(build) = tiers::entry(&led.model, &led.effort) {
            set(&mut now, EXECUTE, build);
            card.set("tiers", now);
        }
    }
}

impl Led {
    pub fn of(card: &Card, built: bool) -> Led {
        let nothing = Value::Null;
        let own = card.0.get("tiers").unwrap_or(&nothing);
        let plan = (
            card.text("model").to_string(),
            first([card.text("effort"), DEFAULT_EFFORT]),
        );
        let execute = (
            first([part(own, EXECUTE, "model"), &plan.0]),
            first([part(own, EXECUTE, "effort"), &plan.1]),
        );
        let (model, effort) = if built { execute.clone() } else { plan };
        let stage = if built { BUILD_SMALL } else { PLAN_SMALL };
        let small = part(own, stage, "effort");
        let small = first([small, SMALL_EFFORT]);
        let review = (part(own, REVIEW, "model"), part(own, REVIEW, "effort"));
        let tiers = [
            tiers::settings(EXECUTE, (&execute.0, &execute.1)),
            tiers::settings(REVIEW, review),
            vec![
                format!("{}_model={}", tiers::SMALL, part(own, stage, "model")),
                format!("{}_effort={small}", tiers::SMALL),
            ],
            speaking::setting(card).into_iter().collect(),
        ];
        Led {
            model,
            effort,
            tiers: tiers.concat(),
        }
    }

    pub fn helping(&self) -> impl Iterator<Item = &String> {
        let lead = format!("{EXECUTE}_");
        let found = self.tiers.iter();
        found.filter(move |line| !line.starts_with(&lead))
    }

    pub fn same(&self, (model, effort): (&str, &str), tiers: &[String]) -> bool {
        (model, effort) == (&self.model, &self.effort) && agents(tiers) == agents(&self.tiers)
    }
}

impl Flow {
    pub(crate) fn chose(&self, id: &str, (model, effort): (&str, &str)) -> Option<Vec<String>> {
        let card = self.store.change(id, |card| {
            let led = Led::of(card, built(card)).model;
            let model = if model.is_empty() { &led } else { model };
            if built(card) {
                let mut now = card.0.get("tiers").cloned().unwrap_or(object(Vec::new()));
                let chosen = tiers::entry(model, effort);
                set(&mut now, EXECUTE, chosen.unwrap_or(object(Vec::new())));
                card.set("tiers", now);
            } else {
                card.set("model", string(model));
                card.say("effort", effort);
            }
            card.clone()
        })?;
        Some(Led::of(&card, built(&card)).tiers)
    }

    pub(crate) fn hands_over(&self, card: &Card) -> bool {
        let next = Led::of(card, true);
        let live = self.runner.live();
        live.get(card.id())
            .is_some_and(|live| !next.same((&live.model, &live.effort), &live.tiers))
    }
}

#[cfg(test)]
mod tests;
