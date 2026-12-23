use crate::card::Card;
use crate::flow::Flow;
use crate::leading::{built, first};
use crate::owners::Owner;
use crate::settings::{Settings, own_choice, own_tiers};
use crate::tiers::{self, BUILD_SMALL, EXECUTE, PLAN_SMALL, REVIEW, part, small};
use crate::value::{object, set, string};
use json::Value;

pub const STAGED: &str = "staged";
pub const NAMED: &str = "named";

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

fn named(card: &mut Card, usual: &Settings) {
    let mut now = card.0.get("tiers").cloned().unwrap_or(object(Vec::new()));
    let shared = &usual.tiers;
    let choice = |name: &str, main: &str| {
        let own = card.text(name);
        let plan = first([own, main]);
        let build = [part(&now, EXECUTE, name), part(shared, EXECUTE, name), main];
        let build = first([&first(build), own]);
        (plan, build)
    };
    let (model, effort) = (
        choice("model", &usual.model),
        choice("effort", &usual.effort),
    );
    let mut found = vec![(EXECUTE, tiers::entry(&model.1, &effort.1))];
    for stage in [PLAN_SMALL, BUILD_SMALL] {
        let each = |name| first([part(&now, stage, name), small(shared, stage, name)]);
        found.push((stage, tiers::entry(&each("model"), &each("effort"))));
    }
    let review = |name| first([part(&now, REVIEW, name), part(shared, REVIEW, name)]);
    found.push((REVIEW, tiers::entry(&review("model"), &review("effort"))));
    for (tier, entry) in found {
        if let Some(entry) = entry {
            set(&mut now, tier, entry);
        }
    }
    card.set("tiers", now);
    card.set("model", string(model.0));
    card.say("effort", &effort.0);
    card.set(NAMED, Value::Bool(true));
}

impl Flow {
    fn settings_for(&self, owner: &Owner) -> Settings {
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

    pub(crate) fn filled(&self) {
        for (mark, work) in [(STAGED, staged as fn(&mut Card, &Settings)), (NAMED, named)] {
            let old = |card: &Card| card.0.get(mark).is_none();
            for card in self.store.all().into_iter().filter(old) {
                let usual = self.usual(&card);
                self.store
                    .changed((card.id(), false), |card| work(card, &usual));
            }
        }
    }
}

#[cfg(test)]
mod tests;
