use super::Session;
use super::catalog::catalog;
use sdk::{Config, Instance, Model};

impl<'a> Session<'a> {
    pub fn models(&mut self) -> (Vec<Model>, Vec<(String, String)>) {
        let mut problems = Vec::new();
        let all = self.parts.providers.iter().map(signed);
        let signed: Vec<(String, Result<Option<Config>, String>)> = all.collect();
        for (id, config) in signed {
            let mut config = match config {
                Ok(Some(config)) => config,
                Ok(None) => continue,
                Err(error) => {
                    problems.push((id, error));
                    continue;
                }
            };
            if self.models.iter().any(|model| model.provider == id) {
                continue;
            }
            match self.listed(&id, &mut config) {
                Ok(models) => self.models.extend(models),
                Err(error) => problems.push((id, error)),
            }
        }
        (self.models.clone(), problems)
    }

    pub fn forget(&mut self, id: &str) {
        self.models.retain(|model| model.provider != id);
    }

    pub fn relist(&mut self, id: &str) -> Result<Vec<Model>, String> {
        self.forget(id);
        let instance = self.parts.found(id)?;
        let Some(mut config) = instance.credentials.get()? else {
            return Ok(Vec::new());
        };
        let models = self.listed(id, &mut config)?;
        self.models.extend(models.iter().cloned());
        Ok(models)
    }

    pub(super) fn listed(&mut self, id: &str, config: &mut Config) -> Result<Vec<Model>, String> {
        let instance = self.parts.found(id)?;
        let before = config.clone();
        let found = catalog(instance, self.host, config);
        if *config != before {
            instance.credentials.put(config)?;
        }
        found
    }

    pub(super) fn learn(&mut self, id: &str, config: &mut Config) {
        if self.models.iter().any(|model| model.provider == id) {
            return;
        }
        if let Ok(models) = self.listed(id, config) {
            self.models.extend(models);
        }
    }
}

fn signed(instance: &Instance) -> (String, Result<Option<Config>, String>) {
    (instance.id().to_string(), instance.credentials.get())
}
