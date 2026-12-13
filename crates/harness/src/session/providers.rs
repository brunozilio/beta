use super::catalog::catalog;
use super::{Listed, Session};
use crate::engine::ctx;
use sdk::settings::{ADDRESS_VARIABLE, KEY_VARIABLE, TOKEN_VARIABLE};
use sdk::{Config, Model, Provider, Tokens};

impl<'a> Session<'a> {
    pub fn providers(&self) -> Vec<Listed> {
        let listed = |provider: &dyn Provider| {
            let info = provider.info();
            let config = self.saved.config(info.id);
            let checked = config.is_some_and(|config| provider.check(config).is_ok());
            let connected = checked || self.saved.lent(info.id);
            Listed { info, connected }
        };
        let all = self.parts.providers.iter();
        all.map(|provider| listed(provider.as_ref())).collect()
    }

    pub(super) fn lend(&mut self) -> Result<(), String> {
        let mut lent = Vec::new();
        for provider in &self.parts.providers {
            let id = provider.info().id;
            if let Some(config) = crate::signin::lent(self.host.env, id)? {
                lent.push((id, config));
                continue;
            }
            let settings = self.saved.settings(id, provider.settings());
            let read = |key: &str| match settings.get(key) {
                "" => None,
                variable => self.host.env.var(variable),
            };
            let given = |key: &str| {
                let value = read(key).map(|value| value.trim().to_string());
                value.filter(|value| !value.is_empty())
            };
            let key = given(KEY_VARIABLE);
            let token = given(TOKEN_VARIABLE);
            if key.is_none() && token.is_none() {
                continue;
            }
            let address = given(ADDRESS_VARIABLE).unwrap_or_default();
            lent.push((id, lent_config(key, token, &address)));
        }
        for (id, config) in lent {
            self.saved.lend(id, config);
        }
        Ok(())
    }

    pub fn setting(&self, id: &str, key: &str) -> String {
        let Ok(provider) = self.parts.provider(id) else {
            return String::new();
        };
        let settings = self.saved.settings(id, provider.settings());
        settings.get(key).to_string()
    }

    pub fn connect(&mut self, id: &str, fields: &[(String, String)]) -> Result<(), String> {
        let provider = self.parts.provider(id)?;
        let settings = self.saved.settings(id, provider.settings());
        let ctx = ctx(self.host, &settings);
        let field = |wanted: &str| {
            let found = fields.iter().find(|(name, _)| name == wanted);
            found.map_or("", |(_, value)| value.trim())
        };
        let (key, address) = (field("key"), field("address"));
        let mut config = if key.is_empty() && address.is_empty() {
            provider.sign_in(&ctx)?
        } else {
            Config {
                api_key: key.to_string(),
                base_url: address.trim_end_matches('/').to_string(),
                ..Config::default()
            }
        };
        provider.check(&config)?;
        self.models.retain(|model| model.provider != id);
        if !address.is_empty() {
            let models = catalog(provider, self.host, &self.saved, &mut config)
                .map_err(|error| format!("{address} did not list its models: {error}"))?;
            self.models.extend(models);
        }
        self.saved.connect(id, config);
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
        for id in self.saved.connected() {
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
            self.saved.keep(id, config.clone());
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

fn lent_config(key: Option<String>, token: Option<String>, address: &str) -> Config {
    let auth = token.map(|access_token| Tokens {
        access_token,
        ..Tokens::default()
    });
    Config {
        api_key: key.unwrap_or_default(),
        base_url: address.trim_end_matches('/').to_string(),
        auth,
        ..Config::default()
    }
}

#[cfg(test)]
mod tests;
