use super::Loaded;
use builtin::agents::choices::Role;
use builtin::project::Offered;
use commands::views::connectors::catalog;
use plugin::guest::Offer;
use plugin::written::Written;
use words::tr;

pub const NAME: &str = "development-workflow";

fn offered(written: Written) -> Offered {
    Offered {
        plugin: NAME.to_string(),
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

fn joined(loaded: &mut Loaded, offer: Offer) -> Result<(), String> {
    for (language, text) in &offer.words {
        words::add(language, text)?;
    }
    presets(loaded, &offer)?;
    loaded.signers.extend(offer.signers);
    let brought = &mut loaded.brought;
    brought.skills.extend(offer.skills.into_iter().map(offered));
    brought.agents.extend(offer.agents.into_iter().map(offered));
    brought.tools.extend(offer.tools);
    brought.hooks.extend(offer.hooks);
    brought
        .roles
        .extend(offer.models.into_iter().map(|model| Role {
            plugin: NAME.to_string(),
            name: model.name,
            about: model.about,
        }));
    Ok(())
}

pub fn built_in(loaded: &mut Loaded) {
    if let Err(why) = development_workflow::offer().and_then(|offer| joined(loaded, offer)) {
        loaded.problems.push(tr!(
            "The development workflow did not load: {}",
            words::translate(&why)
        ));
    }
}

#[cfg(test)]
mod tests;
