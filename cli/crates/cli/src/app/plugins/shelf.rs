use super::copy::{copied, replaced};
use super::fetch::{self, Reach, ran};
use super::page;
use super::{BOARD, FILE, described, folder, installed, plugged};
use crate::trail::{Trail, by_hand};
use builtin::agents::choices::Role;
use commands::{Plugged, Plugins};
use plugin::provider::Signs;
use remote::daemon::Pages;
use sdk::{Config, Ctx};
use std::fs;
use std::path::Path;
use std::sync::Arc;
use words::tr;

pub struct Shelf {
    home: String,
    started: Vec<Plugged>,
    sign_ins: Vec<Arc<Signs>>,
    roles: Vec<Role>,
    trail: Option<Arc<Trail>>,
}

impl Shelf {
    pub fn new(home: &str, started: Vec<Plugged>, sign_ins: Vec<Arc<Signs>>) -> Shelf {
        Shelf {
            home: home.to_string(),
            started,
            sign_ins,
            roles: Vec::new(),
            trail: None,
        }
    }

    pub(crate) fn trailed(self, trail: &Arc<Trail>) -> Shelf {
        let trail = Some(Arc::clone(trail));
        Shelf { trail, ..self }
    }

    fn noted(&self, did: &str, name: &str) {
        let fields = [("plugin", name)];
        match &self.trail {
            Some(trail) => trail.note(did, &fields),
            None => by_hand(Path::new(&self.home), did, &fields),
        }
    }

    pub fn with_roles(self, roles: Vec<Role>) -> Shelf {
        Shelf { roles, ..self }
    }
}

impl Plugins for Shelf {
    fn installed(&self) -> Vec<Plugged> {
        let mut shown = self.started.clone();
        for folder in installed(&self.home) {
            if let Ok(manifest) = described(&folder)
                && !shown.iter().any(|each| each.name == manifest.name)
            {
                shown.push(plugged(&manifest));
            }
        }
        shown
    }

    fn install(&self, from: &str) -> Result<Plugged, String> {
        let named = from.rsplit('/').next().unwrap_or(from);
        let named = named.split('@').next().unwrap_or(named);
        if super::native::within(named) && !Path::new(from).is_dir() {
            return Err(tr!(
                "{} already comes with the program; there is nothing to install.",
                named
            ));
        }
        let source = Path::new(from);
        if !source.is_dir() {
            let http = local::http::Http;
            let reach = Reach {
                http: &http,
                run: &ran,
            };
            let manifest = fetch::install(&reach, &self.home, from)?;
            self.noted("plugin install", &manifest.name);
            return Ok(plugged(&manifest));
        }
        let manifest = described(source)?;
        if !source.join(&manifest.command).is_file() {
            return Err(format!(
                "{} names the program {}, which is not in {}; build the plugin first",
                FILE,
                manifest.command,
                source.display()
            ));
        }
        let shelf = folder(&self.home);
        let staged = shelf.join(format!(".{}-installing", manifest.name));
        let _ = fs::remove_dir_all(&staged);
        copied(source, &staged)?;
        replaced(&staged, &shelf.join(&manifest.name))?;
        self.noted("plugin install", &manifest.name);
        Ok(plugged(&manifest))
    }

    fn update(&self, name: &str) -> Result<Plugged, String> {
        let http = local::http::Http;
        let reach = Reach {
            http: &http,
            run: &ran,
        };
        let manifest = fetch::update(&reach, &self.home, name)?;
        self.noted("plugin update", &manifest.name);
        Ok(plugged(&manifest))
    }

    fn remove(&self, name: &str) -> Result<(), String> {
        let found = installed(&self.home)
            .into_iter()
            .find(|folder| described(folder).is_ok_and(|manifest| manifest.name == name));
        let folder = found
            .ok_or_else(|| format!("no plugin named {name} is installed; /plugins lists them"))?;
        fs::remove_dir_all(&folder)
            .map_err(|error| format!("cannot remove {}: {error}", folder.display()))?;
        self.noted("plugin remove", name);
        Ok(())
    }

    fn models(&self) -> Vec<Role> {
        self.roles.clone()
    }

    fn pages(&self) -> Vec<String> {
        let mut all = vec![BOARD.to_string()];
        all.extend(page::offered(&self.home));
        all
    }

    fn page(&self, plugin: &str, folder: &str) -> Result<String, String> {
        let home = Path::new(&self.home);
        remote::process::ensure(home)?;
        remote::open_page(
            home,
            &remote::Page {
                plugin,
                workspace: folder,
                environment: crate::app::launcher::inherited(),
            },
        )
    }

    fn close_page(&self, plugin: &str) -> Result<bool, String> {
        let home = Path::new(&self.home);
        match remote::running(home) {
            true => remote::close_page(home, plugin),
            false if plugin == BOARD => {
                crate::served::remember(home, false)?;
                Ok(false)
            }
            false => page::Keeper::new(&self.home).close(plugin),
        }
    }

    fn sign_in(&self, provider: &str, ctx: &Ctx) -> Result<Config, String> {
        let found = self.sign_ins.iter().find(|each| each.id() == provider);
        match found {
            Some(signs) => signs.sign_in(ctx),
            None => Err(plugin::provider::none(provider)),
        }
    }
}
