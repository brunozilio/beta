use super::codec::{config_json, holds_secret};
use super::lent::{KEY_VARIABLE, TOKEN_VARIABLE};
use super::{Listed, kept, lent, stored};
use json::Value;
use sdk::credentials::renewed;
use sdk::ports::{Environment, Vault};
use sdk::{Config, Credentials, Instance, Provider, Renew, Renewal, Settings};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

const UNRUN: &str = "the sign-in was not renewed; try again";

#[derive(Clone)]
pub struct Signins<'a> {
    held: Arc<Held<'a>>,
}

struct Held<'a> {
    vault: &'a dyn Vault,
    env: &'a dyn Environment,
    settings: Option<Value>,
    migrated: bool,
    state: Mutex<State>,
    renewing: Mutex<()>,
}

#[derive(Default)]
struct State {
    providers: Vec<Arc<dyn Provider>>,
    stored: Vec<(String, Config)>,
    lent: Vec<(String, Config)>,
}

struct Signed<'a> {
    signins: Signins<'a>,
    id: String,
}

fn found<'c>(all: &'c [(String, Config)], provider: &str) -> Option<&'c Config> {
    all.iter()
        .find(|(id, _)| id == provider)
        .map(|(_, config)| config)
}

impl<'a> Signins<'a> {
    pub fn load(
        config: Option<&Value>,
        vault: &'a dyn Vault,
        env: &'a dyn Environment,
    ) -> Result<Signins<'a>, String> {
        let stored = stored(config, vault)?;
        let mut given = super::listed(config).iter();
        let migrated = given.any(|(_, each)| holds_secret(each));
        if migrated {
            for (id, config) in &stored {
                kept::write(vault, id, Some(config))?;
            }
        }
        let held = Held {
            vault,
            env,
            settings: config.and_then(|config| config.get("settings")).cloned(),
            migrated,
            state: Mutex::new(State {
                stored,
                ..State::default()
            }),
            renewing: Mutex::new(()),
        };
        Ok(Signins {
            held: Arc::new(held),
        })
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.held
            .state
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    pub fn instance(&self, provider: Arc<dyn Provider>) -> Result<Instance<'a>, String> {
        let id = provider.info().id;
        let settings = self.settings_of(provider.as_ref());
        let lent = lent::lent(self.held.env, id, &settings)?;
        let mut state = self.state();
        state.providers.retain(|known| known.info().id != id);
        state.providers.push(Arc::clone(&provider));
        state.lent.retain(|(known, _)| known != id);
        state
            .lent
            .extend(lent.map(|config| (id.to_string(), config)));
        let credentials = Arc::new(Signed {
            signins: self.clone(),
            id: id.to_string(),
        });
        Ok(Instance {
            provider,
            credentials,
            settings,
        })
    }

    pub fn instances(
        &self,
        providers: Vec<Arc<dyn Provider>>,
    ) -> Result<Vec<Instance<'a>>, String> {
        providers
            .into_iter()
            .map(|each| self.instance(each))
            .collect()
    }

    fn settings_of(&self, provider: &dyn Provider) -> Settings {
        let id = provider.info().id;
        let all = self.held.settings.as_ref();
        let given = all.and_then(|all| all.get(id)).and_then(Value::as_object);
        let mut settings = Settings::from_defaults(provider.settings());
        for (key, value) in given.unwrap_or_default() {
            if let Some(value) = value.as_str() {
                settings = settings.with(key, value);
            }
        }
        settings
    }

    pub fn migrated(&self) -> bool {
        self.held.migrated
    }

    pub fn provider(&self, id: &str) -> Result<Arc<dyn Provider>, String> {
        let state = self.state();
        let found = state.providers.iter().find(|each| each.info().id == id);
        found.cloned().ok_or_else(|| {
            let known: Vec<&str> = state.providers.iter().map(|each| each.info().id).collect();
            format!(
                "there is no provider named {id}; use one of: {}",
                known.join(", ")
            )
        })
    }

    pub fn settings(&self, id: &str) -> Settings {
        match self.provider(id) {
            Ok(provider) => self.settings_of(provider.as_ref()),
            Err(_) => Settings::default(),
        }
    }

    pub fn setting(&self, id: &str, key: &str) -> String {
        self.settings(id).get(key).to_string()
    }

    pub fn config(&self, id: &str) -> Option<Config> {
        let state = self.state();
        found(&state.stored, id)
            .or_else(|| found(&state.lent, id))
            .cloned()
    }

    fn fresh(&self, id: &str) -> Option<Config> {
        let Some(cached) = found(&self.state().stored, id).cloned() else {
            return self.config(id);
        };
        let Ok(read) = kept::read(self.held.vault, id, cached.clone()) else {
            return Some(cached);
        };
        if read != cached {
            let mut state = self.state();
            state.stored.retain(|(known, _)| known != id);
            state.stored.push((id.to_string(), read.clone()));
        }
        Some(read)
    }

    pub fn lent(&self, id: &str) -> bool {
        let state = self.state();
        found(&state.stored, id).is_none() && found(&state.lent, id).is_some()
    }

    pub fn listed(&self) -> Vec<Listed> {
        let providers = self.state().providers.clone();
        let listed = |provider: &Arc<dyn Provider>| {
            let info = provider.info();
            let config = self.config(info.id);
            let checked = config.is_some_and(|config| provider.check(&config).is_ok());
            let connected = checked || self.lent(info.id);
            Listed { info, connected }
        };
        providers.iter().map(listed).collect()
    }

    pub fn connect(&self, id: &str, config: Config) -> Result<(), String> {
        kept::write(self.held.vault, id, Some(&config))?;
        let mut state = self.state();
        state.stored.retain(|(known, _)| known != id);
        state.stored.push((id.to_string(), config));
        Ok(())
    }

    pub fn disconnect(&self, id: &str) -> Result<(), String> {
        kept::write(self.held.vault, id, None)?;
        let mut state = self.state();
        state.stored.retain(|(known, _)| known != id);
        state.lent.retain(|(known, _)| known != id);
        Ok(())
    }

    fn keep(&self, id: &str, config: &Config) -> Result<(), String> {
        if !self.lent(id) {
            kept::renew(self.held.vault, id, config)?;
            let mut state = self.state();
            state.stored.retain(|(known, _)| known != id);
            state.stored.push((id.to_string(), config.clone()));
            return Ok(());
        }
        let mut state = self.state();
        state.lent.retain(|(known, _)| known != id);
        state.lent.push((id.to_string(), config.clone()));
        Ok(())
    }

    pub fn providers(&self) -> Value {
        let state = self.state();
        let all = state.stored.iter();
        let each = all.map(|(id, config)| (id.clone(), config_json(config)));
        Value::Object(each.collect())
    }

    pub fn check(&self, model: &str) -> Result<(), String> {
        let (provider, _) = model
            .split_once(':')
            .ok_or_else(|| format!("`{model}` is not a model id; they look like provider:model"))?;
        self.provider(provider)?;
        let named = [KEY_VARIABLE, TOKEN_VARIABLE].map(|key| self.setting(provider, key));
        let named: Vec<&str> = named.iter().map(String::as_str).collect();
        let variable = named.into_iter().filter(|name| !name.is_empty());
        let variable = variable.collect::<Vec<_>>().join(" or ");
        match (self.config(provider), variable.as_str()) {
            (Some(_), _) => Ok(()),
            (None, "") => Err(format!("{provider} is not connected yet; connect it first")),
            (None, variable) => Err(format!(
                "{provider} is not connected yet; connect it first or set {variable}"
            )),
        }
    }
}

impl Credentials for Signed<'_> {
    fn get(&self) -> Result<Option<Config>, String> {
        Ok(self.signins.fresh(&self.id))
    }

    fn put(&self, config: &Config) -> Result<(), String> {
        self.signins.keep(&self.id, config)
    }

    fn renewed(&self, refused: &Config, renew: Renew) -> Result<Renewal, String> {
        let held = &self.signins.held;
        if self.signins.lent(&self.id) {
            let _one = held.renewing.lock().unwrap_or_else(PoisonError::into_inner);
            return renewed(self, refused, renew);
        }
        let mut done = None;
        kept::alone(held.vault, &self.id, &mut || {
            done = Some(renewed(self, refused, renew));
        })?;
        done.unwrap_or_else(|| Err(UNRUN.to_string()))
    }
}
