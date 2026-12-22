use super::Engine;
use crate::session::{Host, catalog};
use runtime::held;
use sdk::{Config, Instance, Model, Provider, Settings};
use std::sync::{Arc, Mutex};

pub struct Account {
    provider: Arc<dyn Provider>,
    pub(crate) settings: Settings,
    pub(crate) config: Mutex<Config>,
    pub(crate) models: Vec<Model>,
    before: Config,
}

pub struct Renewed {
    pub id: &'static str,
    pub config: Option<Config>,
    pub models: Vec<Model>,
}

impl Account {
    pub fn new(instance: &Instance, config: Config, known: &[Model]) -> Self {
        let own = known.iter().filter(|model| model.provider == instance.id());
        Account {
            provider: Arc::clone(&instance.provider),
            settings: instance.settings.clone(),
            config: Mutex::new(config.clone()),
            models: own.cloned().collect(),
            before: config,
        }
    }

    fn listed(mut self, instance: &Instance, host: &Host) -> Self {
        if self.models.is_empty() {
            let mut config = held(&self.config);
            self.models = catalog(instance, host, &mut config).unwrap_or_default();
        }
        self
    }

    pub(crate) fn provider(&self) -> &dyn Provider {
        self.provider.as_ref()
    }

    pub(crate) fn id(&self) -> &'static str {
        self.provider.info().id
    }

    pub fn renewed(&self) -> Renewed {
        let config = held(&self.config).clone();
        Renewed {
            id: self.id(),
            config: (config != self.before).then_some(config),
            models: self.models.clone(),
        }
    }
}

impl Engine<'_> {
    pub(super) fn account(&self, id: &str) -> Result<Arc<Account>, String> {
        if id == self.own.id() {
            return Ok(Arc::clone(&self.own));
        }
        let mut others = held(&self.others);
        if let Some(found) = others.iter().find(|each| each.id() == id) {
            return Ok(Arc::clone(found));
        }
        let instance = self.parts.found(id)?;
        let config = instance.credentials.get()?;
        let config = config.ok_or_else(|| format!("{id} is not connected; connect it first"))?;
        let account = Account::new(instance, config, self.models).listed(instance, self.host);
        let account = Arc::new(account);
        others.push(Arc::clone(&account));
        Ok(account)
    }
}
