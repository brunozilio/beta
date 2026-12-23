use sdk::{Config, Credentials, Instance, Provider, Settings};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

#[derive(Clone, Default)]
pub struct Signins {
    held: Arc<Mutex<BTreeMap<String, Config>>>,
}

struct Signed {
    signins: Signins,
    id: String,
}

impl Signins {
    fn held(&self) -> MutexGuard<'_, BTreeMap<String, Config>> {
        self.held.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn sign(&self, id: &str, config: Config) {
        self.held().insert(id.to_string(), config);
    }

    pub fn get(&self, id: &str) -> Option<Config> {
        self.held().get(id).cloned()
    }

    pub fn credentials(&self, id: &str) -> Arc<dyn Credentials> {
        Arc::new(Signed {
            signins: self.clone(),
            id: id.to_string(),
        })
    }

    pub fn instance(&self, provider: Arc<dyn Provider>) -> Instance<'static> {
        let settings = Settings::from_defaults(provider.settings());
        self.instance_with(provider, settings)
    }

    pub fn instance_with(
        &self,
        provider: Arc<dyn Provider>,
        settings: Settings,
    ) -> Instance<'static> {
        let credentials = self.credentials(provider.info().id);
        Instance {
            provider,
            credentials,
            settings,
        }
    }
}

impl Credentials for Signed {
    fn get(&self) -> Result<Option<Config>, String> {
        Ok(self.signins.get(&self.id))
    }

    fn put(&self, config: &Config) -> Result<(), String> {
        self.signins.sign(&self.id, config.clone());
        Ok(())
    }
}

pub struct Unsigned;

impl Credentials for Unsigned {
    fn get(&self) -> Result<Option<Config>, String> {
        Ok(None)
    }

    fn put(&self, _config: &Config) -> Result<(), String> {
        Ok(())
    }
}
