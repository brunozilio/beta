use crate::card::Card;
use crate::flow::Flow;
use crate::owners::Owner;
use crate::settings::{Settings, own_choice, own_tiers};
use crate::speaking;
use crate::tiers::{self, BUILD_SMALL, EXECUTE, PLAN_SMALL, REVIEW, part, small};
use crate::value::{object, set, string};
use json::Value;

pub const STAGED: &str = "staged";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Led {
    pub model: String,
    pub effort: String,
    pub tiers: Vec<String>,
}

fn first<const N: usize>(given: [&str; N]) -> String {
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

impl Led {
    pub fn of(card: &Card, usual: &Settings, built: bool) -> Led {
        let nothing = Value::Null;
        let own = card.0.get("tiers").unwrap_or(&nothing);
        let shared = &usual.tiers;
        let build = |name: &str, main: &str| {
            first([part(own, EXECUTE, name), part(shared, EXECUTE, name), main])
        };
        let main = match usual.model.as_str() {
            "" => card.text("model"),
            model => model,
        };
        let execute = (build("model", main), build("effort", &usual.effort));
        let (model, effort) = match built {
            true => execute.clone(),
            false => (
                first([card.text("model"), &usual.model]),
                first([card.text("effort"), &usual.effort]),
            ),
        };
        let stage = if built { BUILD_SMALL } else { PLAN_SMALL };
        let helper = |name| first([part(own, stage, name), small(shared, stage, name)]);
        let review = (part(own, REVIEW, "model"), part(own, REVIEW, "effort"));
        let tiers = [
            tiers::settings(EXECUTE, (&execute.0, &execute.1)),
            tiers::settings(REVIEW, review),
            tiers::settings(tiers::SMALL, (&helper("model"), &helper("effort"))),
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

fn staged(card: &mut Card, usual: &Settings) {
    let given = card.0.get("tiers").cloned().unwrap_or(Value::Null);
    let mut now = tiers::split(&given);
    let past = built(card);
    let keeps = |name: &str, main: &str| {
        let own = card.text(name);
        match past {
            true if own.is_empty() && !part(&usual.tiers, EXECUTE, name).is_empty() => {
                main.to_string()
            }
            true => own.to_string(),
            false => first([part(&given, EXECUTE, name), own]),
        }
    };
    let (model, effort) = (keeps("model", &usual.model), keeps("effort", &usual.effort));
    let build = tiers::entry(&model, &effort);
    set(&mut now, EXECUTE, build.unwrap_or(object(Vec::new())));
    card.set("tiers", now);
    card.set(STAGED, Value::Bool(true));
}

impl Flow {
    pub(crate) fn settings_for(&self, owner: &Owner) -> Settings {
        let mut settings = self.delivery.settings(self);
        if owner.runs_it {
            return settings;
        }
        let folder = owner.folder(&self.delivery.home);
        let (model, effort) = own_choice(&folder);
        tiers::laid(&own_tiers(&folder), &mut settings.tiers);
        if !model.is_empty() {
            settings.model = model;
        }
        if !effort.is_empty() {
            settings.effort = effort;
        }
        settings
    }

    fn usual(&self, card: &Card) -> Settings {
        match Owner::of(card) {
            Some(owner) => self.settings_for(&owner),
            None => self.delivery.settings(self),
        }
    }

    pub(crate) fn led(&self, card: &Card, built: bool) -> Led {
        Led::of(card, &self.usual(card), built)
    }

    pub(crate) fn staged(&self) {
        let old = |card: &Card| card.0.get(STAGED).is_none();
        for card in self.store.all().into_iter().filter(old) {
            let usual = self.usual(&card);
            let work = |card: &mut Card| staged(card, &usual);
            self.store.changed((card.id(), false), work);
        }
    }

    pub(crate) fn chose(&self, id: &str, (model, effort): (&str, &str)) -> Option<Vec<String>> {
        let usual = self.default_model(&self.store.get(id)?);
        let card = self.store.change(id, |card| {
            if built(card) {
                let mut now = card.0.get("tiers").cloned().unwrap_or(object(Vec::new()));
                let chosen = tiers::entry(model, effort);
                set(&mut now, EXECUTE, chosen.unwrap_or(object(Vec::new())));
                card.set("tiers", now);
            } else {
                card.set("model", string(if usual == model { "" } else { model }));
                card.say("effort", effort);
            }
            card.clone()
        })?;
        Some(self.led(&card, built(&card)).tiers)
    }

    pub(crate) fn hands_over(&self, card: &Card) -> bool {
        let next = self.led(card, true);
        let live = self.runner.live();
        live.get(card.id())
            .is_some_and(|live| !next.same((&live.model, &live.effort), &live.tiers))
    }
}

#[cfg(test)]
mod tests;
