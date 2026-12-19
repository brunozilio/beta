use super::Loaded;
use builtin::agents::choices::{Role, Tiered};
use builtin::project::Offered;
use commands::views::connectors::catalog;
use plugin::guest::Offer;
use plugin::provider::Signs;
use plugin::written::Written;
use std::sync::Arc;
use words::tr;

type Team = (&'static str, fn() -> Result<Offer, String>);

pub const NAME: &str = "development-workflow";
const TEAMS: [Team; 2] = [
    (NAME, development_workflow::offer),
    ("agency", agency::offer),
];
const FORMER: [&str; 7] = [
    "provider-antigravity",
    "provider-chatgpt",
    "provider-claude",
    "provider-github-copilot",
    "provider-grok",
    "provider-kiro",
    "provider-openai-compatible",
];

pub fn within(name: &str) -> bool {
    FORMER.contains(&name) || TEAMS.iter().any(|(team, _)| *team == name)
}

fn offered(plugin: &'static str) -> impl Fn(Written) -> Offered {
    move |written| Offered {
        plugin: plugin.to_string(),
        name: written.name,
        document: written.document,
    }
}

fn presets(loaded: &mut Loaded, offer: &Offer) -> Result<(), String> {
    for each in &offer.connectors {
        loaded.catalog.add(catalog::preset(each)?)?;
    }
    for each in &offer.watches {
        loaded.catalog.watch(catalog::watching(each)?)?;
    }
    Ok(())
}

fn joined(loaded: &mut Loaded, plugin: &'static str, offer: Offer) -> Result<(), String> {
    for (language, text) in &offer.words {
        words::add(language, text)?;
    }
    presets(loaded, &offer)?;
    loaded.signers.extend(offer.signers);
    let brought = &mut loaded.brought;
    brought
        .skills
        .extend(offer.skills.into_iter().map(offered(plugin)));
    brought
        .agents
        .extend(offer.agents.into_iter().map(offered(plugin)));
    brought.tools.extend(offer.tools);
    brought.hooks.extend(offer.hooks);
    brought
        .roles
        .extend(offer.models.into_iter().map(|model| Role {
            plugin: plugin.to_string(),
            name: model.name,
            about: model.about,
        }));
    Ok(())
}

fn provided(loaded: &mut Loaded) {
    for built in providers::all() {
        let id = built.provider.info().id;
        if loaded.providers.iter().any(|known| known.info().id == id) {
            continue;
        }
        loaded.providers.push(built.provider);
        let sign_in = built.sign_in.map(|sign_in| Signs::here(id, sign_in));
        loaded.sign_ins.extend(sign_in.map(Arc::new));
        let tiers = built.tiers.into_iter();
        let tiers = tiers.map(|[provider, tier, model]| Tiered {
            provider: provider.to_string(),
            tier: tier.to_string(),
            model: model.to_string(),
        });
        loaded.brought.tiers.extend(tiers);
    }
}

pub fn built_in(loaded: &mut Loaded) {
    provided(loaded);
    for (name, offer) in TEAMS {
        if let Err(why) = offer().and_then(|offer| joined(loaded, name, offer)) {
            loaded.problems.push(tr!(
                "The team {} did not load: {}",
                name,
                words::translate(&why)
            ));
        }
    }
}

#[cfg(test)]
mod tests;
