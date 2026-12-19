use super::Providers;
use builtin::agents::choices::Tiered;
use builtin::project::Brought;
use commands::Plugged;
use commands::views::connectors::catalog::{self, Catalog};
use plugin::gateway::Gateway;
use plugin::host::Opened;
use plugin::manifest::{self, FILE, Manifest};
use plugin::provider::Signs;
use signing::Signer;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use words::tr;

mod brought;
mod copy;
pub mod fetch;
mod flows;
mod lent;
mod native;
mod page;
mod shelf;

pub use flows::refreshed;
pub use native::NAME as BOARD;
pub use page::{Keeper, retire_board};
pub use shelf::Shelf;

const FOLDER: &str = "plugins";

pub struct Loaded {
    pub providers: Providers,
    pub problems: Vec<String>,
    pub plugged: Vec<Plugged>,
    pub signers: Vec<Arc<dyn Signer>>,
    pub sign_ins: Vec<Arc<Signs>>,
    pub gateways: Vec<Arc<dyn Gateway>>,
    pub catalog: Catalog,
    pub brought: Brought,
}

impl Loaded {
    pub fn empty(providers: Providers) -> Self {
        Self {
            providers,
            problems: Vec::new(),
            plugged: Vec::new(),
            signers: Vec::new(),
            sign_ins: Vec::new(),
            gateways: Vec::new(),
            catalog: Catalog::default(),
            brought: Brought::default(),
        }
    }
}

fn folder(home: &str) -> PathBuf {
    Path::new(home).join(FOLDER)
}

pub fn installed(home: &str) -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = fs::read_dir(folder(home))
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.join(FILE).is_file())
        .filter(|path| !described(path).is_ok_and(|manifest| native::within(&manifest.name)))
        .collect();
    found.sort();
    found
}

fn described(folder: &Path) -> Result<Manifest, String> {
    let source = fs::read_to_string(folder.join(FILE))
        .map_err(|_| format!("{} holds no {FILE}; it is not a plugin", folder.display()))?;
    manifest::read(&source)
}

fn opened(folder: &Path) -> Result<Opened, String> {
    let manifest = described(folder)?;
    let started = local::plugin::start(folder, &manifest.command)?;
    plugin::host::open(manifest, started.output, Box::new(started.input))
}

fn plugged(manifest: &Manifest) -> Plugged {
    Plugged {
        name: manifest.name.clone(),
        version: manifest.version.clone(),
        description: manifest.description.clone(),
        offers: Vec::new(),
        problem: None,
    }
}

fn providers(loaded: &mut Loaded, opened: &mut Opened, shown: &mut Plugged) {
    for offered in std::mem::take(&mut opened.providers) {
        let id = offered.info().id;
        if loaded.providers.iter().any(|known| known.info().id == id) {
            loaded.problems.push(tr!(
                "The plugin {} offers the provider {}, which this program already has; it was left out.",
                opened.manifest.name,
                id
            ));
        } else {
            shown.offers.push(id.to_string());
            loaded.providers.push(offered);
            let signs = opened.sign_ins.iter().position(|each| each.id() == id);
            if let Some(at) = signs {
                loaded.sign_ins.push(Arc::new(opened.sign_ins.remove(at)));
            }
            let tiers = opened.tiers.iter().filter(|[provider, ..]| provider == id);
            loaded
                .brought
                .tiers
                .extend(tiers.map(|[provider, tier, model]| Tiered {
                    provider: provider.clone(),
                    tier: tier.clone(),
                    model: model.clone(),
                }));
        }
    }
}

fn signers(loaded: &mut Loaded, opened: &mut Opened, shown: &mut Plugged) {
    for offered in std::mem::take(&mut opened.signers) {
        let scheme = offered.scheme().to_string();
        if loaded.signers.iter().any(|known| known.scheme() == scheme) {
            loaded.problems.push(tr!(
                "The plugin {} signs with the {} scheme, which another plugin already signs; it was left out.",
                opened.manifest.name,
                scheme
            ));
        } else {
            shown.offers.push(tr!("{} signatures", scheme));
            loaded.signers.push(offered);
        }
    }
}

fn gateways(loaded: &mut Loaded, opened: &mut Opened, shown: &mut Plugged) {
    for offered in std::mem::take(&mut opened.gateways) {
        let name = offered.name().to_string();
        if loaded.gateways.iter().any(|known| known.name() == name) {
            loaded.problems.push(tr!(
                "The plugin {} opens the {} gateway, which another plugin already opens; it was left out.",
                opened.manifest.name,
                name
            ));
        } else {
            shown.offers.push(name);
            loaded.gateways.push(offered);
        }
    }
}

fn presets(loaded: &mut Loaded, opened: &Opened, shown: &mut Plugged) {
    let plugin = &opened.manifest.name;
    let mut refused = |name: &str, why: String| {
        loaded.problems.push(tr!(
            "The plugin {} offers {}, which was left out: {}",
            plugin,
            name,
            words::translate(&why)
        ));
    };
    for offered in &opened.connectors {
        let name = offered
            .get("name")
            .and_then(json::Value::as_str)
            .unwrap_or("?");
        match catalog::preset(offered).and_then(|found| loaded.catalog.add(found)) {
            Ok(()) => shown.offers.push(name.to_string()),
            Err(why) => refused(name, why),
        }
    }
    for offered in &opened.watches {
        let name = offered
            .get("name")
            .and_then(json::Value::as_str)
            .unwrap_or("?");
        match catalog::watching(offered).and_then(|found| loaded.catalog.watch(found)) {
            Ok(()) => shown.offers.push(name.to_string()),
            Err(why) => refused(name, why),
        }
    }
}

fn joined(loaded: &mut Loaded, mut opened: Opened, home: &str) {
    let mut shown = plugged(&opened.manifest);
    providers(loaded, &mut opened, &mut shown);
    signers(loaded, &mut opened, &mut shown);
    gateways(loaded, &mut opened, &mut shown);
    presets(loaded, &opened, &mut shown);
    brought::taken(&mut loaded.brought, &mut opened, &mut shown);
    flows::shelved(home, &mut opened, &mut shown, &mut loaded.problems);
    lent::lent(
        &mut loaded.brought,
        &mut opened,
        &mut shown,
        &mut loaded.problems,
    );
    loaded.plugged.push(shown);
}

fn spoken(opened: &Opened) -> Option<String> {
    let added = opened.words.iter();
    let failed = added.filter_map(|(language, text)| words::add(language, text).err());
    let failed: Vec<String> = failed.collect();
    (!failed.is_empty()).then(|| failed.join("; "))
}

fn failed(loaded: &mut Loaded, folder: &Path, error: &str) {
    let name = folder
        .file_name()
        .map(|name| name.to_string_lossy().into_owned());
    let mut shown = described(folder).map_or_else(
        |_| Plugged {
            name: name.unwrap_or_default(),
            ..Plugged::default()
        },
        |manifest| plugged(&manifest),
    );
    shown.problem = Some(error.to_string());
    loaded.plugged.push(shown);
    loaded.problems.push(tr!(
        "The plugin in {} did not start: {}",
        folder.display(),
        words::translate(error)
    ));
}

pub fn added(providers: Providers, home: &str) -> Loaded {
    let mut loaded = Loaded::empty(providers);
    native::built_in(&mut loaded);
    let started: Vec<(PathBuf, Result<Opened, String>)> = installed(home)
        .into_iter()
        .map(|folder| {
            let found = opened(&folder);
            (folder, found)
        })
        .collect();
    let unspoken: Vec<(String, String)> = started
        .iter()
        .filter_map(|(_, found)| found.as_ref().ok())
        .filter_map(|opened| spoken(opened).map(|why| (opened.manifest.name.clone(), why)))
        .collect();
    for (name, why) in unspoken {
        loaded.problems.push(tr!(
            "The plugin {} brought texts that were left out: {}",
            name,
            why
        ));
    }
    for (folder, found) in started {
        match found {
            Ok(opened) => joined(&mut loaded, opened, home),
            Err(error) => failed(&mut loaded, &folder, &error),
        }
    }
    loaded
}

#[cfg(test)]
mod tests;
