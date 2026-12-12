use crate::codec::{config_from, config_json, holds_secret, object, string, text};
use crate::hooks::{self, Hook};
use crate::kept;
use json::Value;
use sdk::ports::{Store, Vault};
use sdk::{Config, Setting, Settings};

pub const KEYS: [&str; 20] = [
    "model",
    "effort",
    "style",
    "language",
    "small_model",
    "small_effort",
    "execute_model",
    "review_model",
    "advisor",
    "insights",
    "suggest",
    "reminders",
    "meter",
    "code_mode",
    "providers",
    "settings",
    "hooks",
    "connectors",
    "environment",
    "telemetry",
];

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Saved {
    pub model: String,
    pub effort: String,
    pub style: String,
    pub language: String,
    pub small_model: String,
    pub small_effort: String,
    pub execute_model: String,
    pub review_model: String,
    pub advisor: bool,
    pub insights: bool,
    pub suggest: bool,
    pub reminders: Option<Value>,
    pub meter: Option<bool>,
    pub code_mode: Option<bool>,
    pub providers: Vec<(String, Config)>,
    lent: Vec<(String, Config)>,
    pub hooks: Vec<Hook>,
    pub secrets_in_config: bool,
    dropped: Vec<String>,
    settings: Option<Value>,
    raw_hooks: Option<Value>,
    connectors: Option<Value>,
    environment: Option<Value>,
    telemetry: Option<Value>,
    sections: Vec<(String, Value)>,
    pinned: Option<(String, String)>,
}

fn listed(value: &Value) -> &[(String, Value)] {
    let listed = value.get("providers").and_then(Value::as_object);
    listed.unwrap_or_default()
}

fn providers(value: &Value, vault: &dyn Vault) -> Result<Vec<(String, Config)>, String> {
    let read = |(id, config): &(String, Value)| {
        if holds_secret(config) {
            return Ok((id.clone(), config_from(config)));
        }
        Ok((id.clone(), kept::read(vault, id, config_from(config))?))
    };
    listed(value).iter().map(read).collect()
}

fn found<'a>(listed: &'a [(String, Config)], provider: &str) -> Option<&'a Config> {
    let found = listed.iter().find(|(id, _)| id == provider);
    found.map(|(_, config)| config)
}

fn sections(value: &Value) -> Vec<(String, Value)> {
    let all = value.as_object().unwrap_or_default().iter();
    all.filter(|(key, _)| !KEYS.contains(&key.as_str()))
        .cloned()
        .collect()
}

impl Saved {
    pub fn load(store: &dyn Store, vault: &dyn Vault) -> Result<Saved, String> {
        let Some(value) = store.config()? else {
            return Ok(Saved::default());
        };
        let raw_hooks = value.get("hooks").cloned();
        Ok(Saved {
            model: text(&value, "model").to_string(),
            effort: text(&value, "effort").to_string(),
            style: text(&value, "style").to_string(),
            language: text(&value, "language").to_string(),
            small_model: text(&value, "small_model").to_string(),
            small_effort: text(&value, "small_effort").to_string(),
            execute_model: text(&value, "execute_model").to_string(),
            review_model: text(&value, "review_model").to_string(),
            advisor: matches!(value.get("advisor"), Some(Value::Bool(true))),
            insights: matches!(value.get("insights"), Some(Value::Bool(true))),
            suggest: matches!(value.get("suggest"), Some(Value::Bool(true))),
            reminders: value.get("reminders").cloned(),
            meter: match value.get("meter") {
                Some(Value::Bool(on)) => Some(*on),
                _ => None,
            },
            code_mode: match value.get("code_mode") {
                Some(Value::Bool(on)) => Some(*on),
                _ => None,
            },
            providers: providers(&value, vault)?,
            lent: Vec::new(),
            secrets_in_config: listed(&value).iter().any(|(_, each)| holds_secret(each)),
            dropped: Vec::new(),
            hooks: hooks::parse(raw_hooks.as_ref())
                .map_err(|error| format!("the hooks in the configuration: {error}"))?,
            settings: value.get("settings").cloned(),
            raw_hooks,
            connectors: value.get("connectors").cloned(),
            telemetry: value.get("telemetry").cloned(),
            environment: value.get("environment").cloned(),
            sections: sections(&value),
            pinned: None,
        })
    }

    pub fn pin(&mut self, model: &str, effort: &str) {
        if self.pinned.is_none() {
            self.pinned = Some((self.model.clone(), self.effort.clone()));
        }
        self.model = model.to_string();
        self.effort = effort.to_string();
    }

    pub fn value(&self) -> Value {
        let providers = self.providers.iter();
        let providers = providers.map(|(id, config)| (id.clone(), config_json(config)));
        let (model, effort) = match &self.pinned {
            Some((model, effort)) => (model, effort),
            None => (&self.model, &self.effort),
        };
        let mut fields = vec![
            ("model", string(model)),
            ("effort", string(effort)),
            ("style", string(&self.style)),
            ("language", string(&self.language)),
            ("small_model", string(&self.small_model)),
            ("small_effort", string(&self.small_effort)),
            ("execute_model", string(&self.execute_model)),
            ("review_model", string(&self.review_model)),
            ("advisor", Value::Bool(self.advisor)),
            ("insights", Value::Bool(self.insights)),
            ("suggest", Value::Bool(self.suggest)),
            ("providers", Value::Object(providers.collect())),
            (
                "settings",
                self.settings.clone().unwrap_or(Value::Object(Vec::new())),
            ),
            (
                "hooks",
                self.raw_hooks.clone().unwrap_or(Value::Array(Vec::new())),
            ),
            (
                "connectors",
                self.connectors.clone().unwrap_or(Value::Array(Vec::new())),
            ),
            (
                "environment",
                self.environment.clone().unwrap_or(Value::Array(Vec::new())),
            ),
        ];
        fields.extend(self.telemetry.clone().map(|kept| ("telemetry", kept)));
        fields.extend(self.reminders.clone().map(|kept| ("reminders", kept)));
        fields.extend(self.meter.map(|on| ("meter", Value::Bool(on))));
        fields.extend(self.code_mode.map(|on| ("code_mode", Value::Bool(on))));
        let sections = self.sections.iter();
        fields.extend(sections.map(|(key, value)| (key.as_str(), value.clone())));
        object(fields)
    }

    pub fn config(&self, provider: &str) -> Option<&Config> {
        found(&self.providers, provider).or_else(|| found(&self.lent, provider))
    }

    pub fn lend(&mut self, provider: &str, config: Config) {
        self.lent.retain(|(id, _)| id != provider);
        self.lent.push((provider.to_string(), config));
    }

    pub fn lent(&self, provider: &str) -> bool {
        let stored = self.providers.iter().any(|(id, _)| id == provider);
        !stored && self.lent.iter().any(|(id, _)| id == provider)
    }

    pub fn keep(&mut self, provider: &str, config: Config) {
        if self.lent(provider) {
            self.lend(provider, config);
        } else {
            self.connect(provider, config);
        }
    }

    pub fn connected(&self) -> Vec<String> {
        let mut ids: Vec<String> = self.providers.iter().map(|(id, _)| id.clone()).collect();
        let lent = self.lent.iter().map(|(id, _)| id);
        ids.extend(lent.filter(|id| self.lent(id)).cloned());
        ids
    }

    pub fn connect(&mut self, provider: &str, config: Config) {
        self.providers.retain(|(id, _)| id != provider);
        self.dropped.retain(|id| id != provider);
        self.providers.push((provider.to_string(), config));
    }

    pub fn disconnect(&mut self, provider: &str) {
        self.providers.retain(|(id, _)| id != provider);
        self.lent.retain(|(id, _)| id != provider);
        self.dropped.push(provider.to_string());
    }

    pub fn keep_secrets(&self, vault: &dyn Vault) -> Result<(), String> {
        for (id, config) in &self.providers {
            kept::write(vault, id, Some(config))?;
        }
        for id in &self.dropped {
            kept::write(vault, id, None)?;
        }
        Ok(())
    }

    pub fn connectors(&self) -> &[Value] {
        let listed = self.connectors.as_ref().and_then(Value::as_array);
        listed.unwrap_or_default()
    }

    pub fn set_connectors(&mut self, connectors: Vec<Value>) {
        self.connectors = Some(Value::Array(connectors));
    }

    pub fn section(&self, key: &str) -> Option<&Value> {
        let found = self.sections.iter().find(|(name, _)| name == key);
        found.map(|(_, value)| value)
    }

    pub fn set_section(&mut self, key: &str, value: Option<Value>) -> Result<(), String> {
        if KEYS.contains(&key) {
            return Err(format!(
                "{key} is kept by its own setting in config.json; change it with its command"
            ));
        }
        self.sections.retain(|(name, _)| name != key);
        self.sections
            .extend(value.map(|value| (key.to_string(), value)));
        Ok(())
    }

    pub fn settings(&self, provider: &str, schema: &[Setting]) -> Settings {
        let all = self.settings.as_ref();
        let given = all
            .and_then(|all| all.get(provider))
            .and_then(Value::as_object);
        let mut settings = Settings::from_defaults(schema);
        for (key, value) in given.unwrap_or_default() {
            if let Some(value) = value.as_str() {
                settings = settings.with(key, value);
            }
        }
        settings
    }
}

#[cfg(test)]
mod tests;
