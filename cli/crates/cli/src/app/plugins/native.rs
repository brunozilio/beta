use super::Loaded;
use builtin::agents::choices::{Role, Tiered};
use builtin::project::Offered;
use commands::views::connectors::catalog;
use plugin::guest::Offer;
use plugin::provider::Signs;
use plugin::written::Written;
use std::sync::Arc;
use words::tr;

pub const NAME: &str = "development-workflow";
const AGENCY: &str = "agency";
const FORMER: [&str; 9] = [
    NAME,
    AGENCY,
    "provider-antigravity",
    "provider-chatgpt",
    "provider-claude",
    "provider-github-copilot",
    "provider-grok",
    "provider-kiro",
    "provider-openai-compatible",
];

pub fn within(name: &str) -> bool {
    FORMER.contains(&name)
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
    let workflow = development_workflow::offer();
    if let Err(why) = workflow.and_then(|offer| joined(loaded, NAME, offer)) {
        loaded.problems.push(tr!(
            "The development workflow did not load: {}",
            words::translate(&why)
        ));
    }
    if let Err(why) = joined(loaded, AGENCY, agency::offer()) {
        loaded.problems.push(words::translate(&why));
    }
}

#[cfg(test)]
mod tests;
