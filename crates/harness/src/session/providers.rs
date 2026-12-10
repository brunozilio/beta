use super::catalog::catalog;
use super::{Listed, Session};
use crate::engine::ctx;
use sdk::{Config, Model, Provider};

impl<'a> Session<'a> {
    pub fn providers(&self) -> Vec<Listed> {
        let listed = |provider: &dyn Provider| {
            let info = provider.info();
            let config = self.saved.config(info.id);
            let connected = config.is_some_and(|config| provider.check(config).is_ok());
            Listed { info, connected }
        };
        let all = self.parts.providers.iter();
        all.map(|provider| listed(provider.as_ref())).collect()
    }

    pub fn connect(&mut self, id: &str, fields: &[(String, String)]) -> Result<(), String> {
        let provider = self.parts.provider(id)?;
        let settings = self.saved.settings(id, provider.settings());
        let ctx = ctx(self.host, &settings);
        let key = fields.iter().find(|(name, _)| name == "key");
        let key = key.map_or("", |(_, value)| value.trim());
        let config = if key.is_empty() {
            provider.sign_in(&ctx)?
        } else {
            Config {
                api_key: key.to_string(),
                ..Config::default()
            }
        };
        provider.check(&config)?;
        self.saved.connect(id, config);
        self.models.retain(|model| model.provider != id);
        self.save()
    }

    pub fn disconnect(&mut self, id: &str) -> Result<(), String> {
        self.saved.disconnect(id);
        self.models.retain(|model| model.provider != id);
        if self.saved.model.starts_with(&format!("{id}:")) {
            self.saved.model.clear();
        }
        self.save()
    }

    pub fn models(&mut self) -> (Vec<Model>, Vec<(String, String)>) {
        let mut problems = Vec::new();
        let ids: Vec<String> = self
            .saved
            .providers
            .iter()
            .map(|(id, _)| id.clone())
            .collect();
        for id in ids {
            let listed = self.models.iter().any(|model| model.provider == id);
            if listed || self.parts.provider(&id).is_err() {
                continue;
            }
            let Some(mut config) = self.saved.config(&id).cloned() else {
                continue;
            };
            match self.listed(&id, &mut config) {
                Ok(models) => self.models.extend(models),
                Err(error) => problems.push((id, error)),
            }
        }
        (self.models.clone(), problems)
    }

    pub(super) fn listed(&mut self, id: &str, config: &mut Config) -> Result<Vec<Model>, String> {
        let provider = self.parts.provider(id)?;
        let before = config.clone();
        let found = catalog(provider, self.host, &self.saved, config);
        if *config != before {
            self.saved.connect(id, config.clone());
            self.save()?;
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
