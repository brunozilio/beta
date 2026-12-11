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
    "context_editing",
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
    pub context_editing: bool,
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
            context_editing: matches!(value.get("context_editing"), Some(Value::Bool(true))),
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
        if self.context_editing {
            fields.push(("context_editing", Value::Bool(true)));
        }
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
mod tests {
    use super::Saved;
    use sdk::ports::Store;
    use sdk::{Config, Setting};
    use testkit::Shelf;

    #[test]
    fn a_missing_file_is_an_empty_configuration() {
        assert_eq!(
            Saved::load(&Shelf::default(), &Shelf::default()),
            Ok(Saved::default())
        );
    }

    #[test]
    fn a_pinned_model_and_effort_are_used_but_never_written() {
        let files = Shelf::default();
        files.configure(r#"{"model":"lines:m1","effort":"high"}"#);
        let mut saved = Saved::load(&files, &files).unwrap();
        saved.pin("lines:m2", "low");
        saved.pin("lines:m3", "max");
        assert_eq!(
            (saved.model.as_str(), saved.effort.as_str()),
            ("lines:m3", "max")
        );
        let value = saved.value();
        assert_eq!(
            value.get("model").and_then(json::Value::as_str),
            Some("lines:m1")
        );
        assert_eq!(
            value.get("effort").and_then(json::Value::as_str),
            Some("high")
        );
    }

    #[test]
    fn what_is_saved_is_what_loads_including_parts_this_code_does_not_edit() {
        let files = Shelf::default();
        let text = r#"{"model":"lines:m1","effort":"high","providers":{},
            "settings":{"lines":{"api":"http://local"}},
            "hooks":[{"on":"stop","command":"make check"}],
            "connectors":[{"name":"jira","url":"https://jira.test","token":"JIRA_TOKEN"}],
            "telemetry":{"endpoint":"http://localhost:4318"},
            "environment":["ORACLE_HOME"]}"#;
        files.configure(text);
        let mut saved = Saved::load(&files, &files).unwrap();
        saved.connect(
            "lines",
            Config {
                api_key: "k".to_string(),
                ..Config::default()
            },
        );
        saved.keep_secrets(&files).unwrap();
        files.save_config(&saved.value()).unwrap();
        let again = Saved::load(&files, &files).unwrap();
        assert_eq!(again, saved);
        assert_eq!(again.hooks.len(), 1);
        assert!(files.saved().contains("JIRA_TOKEN"));
        assert!(files.saved().contains("localhost:4318"));
        assert!(files.saved().contains("ORACLE_HOME"));
        assert_eq!(again.connectors().len(), 1);
        saved.set_connectors(Vec::new());
        files.save_config(&saved.value()).unwrap();
        assert!(Saved::load(&files, &files).unwrap().connectors().is_empty());
        assert_eq!(
            again.config("lines").map(|config| config.api_key.as_str()),
            Some("k")
        );
    }

    #[test]
    fn provider_secrets_in_config_json_win_move_to_the_vault_and_go_when_disconnected() {
        let files = Shelf::default();
        files.configure(
            r#"{"providers":{"lines":{"base_url":"http://local","auth":{"access_token":"tok"}}}}"#,
        );
        let saved = Saved::load(&files, &files).unwrap();
        assert!(saved.secrets_in_config);
        let stale = json::parse(r#"{"auth":{"access_token":"stale"}}"#).unwrap();
        sdk::ports::Vault::put(&files, "provider:lines", Some(&stale)).unwrap();
        let mut saved = Saved::load(&files, &files).unwrap();
        saved.keep_secrets(&files).unwrap();
        files.save_config(&saved.value()).unwrap();
        assert!(!files.saved().contains("tok"), "{}", files.saved());
        assert!(files.saved().contains("http://local"));
        let again = Saved::load(&files, &files).unwrap();
        assert!(!again.secrets_in_config);
        let auth = again.config("lines").and_then(|config| config.auth.clone());
        assert_eq!(auth.map(|auth| auth.access_token), Some("tok".to_string()));
        saved.disconnect("lines");
        saved.keep_secrets(&files).unwrap();
        assert_eq!(sdk::ports::Vault::get(&files, "provider:lines"), Ok(None));
    }

    #[test]
    fn the_chosen_small_and_execute_models_are_saved_and_read_back() {
        let files = Shelf::default();
        let saved = Saved {
            small_model: "lines:m2".to_string(),
            execute_model: "lines:m3".to_string(),
            review_model: "lines:m4".to_string(),
            ..Saved::default()
        };
        files.save_config(&saved.value()).unwrap();
        assert!(files.saved().contains(r#""execute_model":"lines:m3""#));
        assert!(files.saved().contains(r#""review_model":"lines:m4""#));
        let again = Saved::load(&files, &files).unwrap();
        assert_eq!(
            (again.small_model.as_str(), again.execute_model.as_str()),
            ("lines:m2", "lines:m3")
        );
    }

    #[test]
    fn the_chosen_language_is_saved_and_read_back() {
        let files = Shelf::default();
        let saved = Saved {
            language: "Portuguese".to_string(),
            ..Saved::default()
        };
        files.save_config(&saved.value()).unwrap();
        assert!(files.saved().contains(r#""language":"Portuguese""#));
        assert_eq!(Saved::load(&files, &files).unwrap().language, "Portuguese");
    }

    #[test]
    fn the_reminders_and_meter_settings_are_read_back_as_written_and_left_out_when_absent() {
        let files = Shelf::default();
        files.configure(r#"{"reminders":{"verify":false}}"#);
        let saved = Saved::load(&files, &files).unwrap();
        files.save_config(&saved.value()).unwrap();
        assert!(files.saved().contains(r#""reminders":{"verify":false}"#));
        files.save_config(&Saved::default().value()).unwrap();
        assert!(!files.saved().contains("reminders") && !files.saved().contains("meter"));
        files.configure(r#"{"meter":false}"#);
        let saved = Saved::load(&files, &files).unwrap();
        assert_eq!(saved.meter, Some(false));
        files.save_config(&saved.value()).unwrap();
        assert!(files.saved().contains(r#""meter":false"#));
    }

    #[test]
    fn context_editing_is_off_unless_the_file_turns_it_on_and_is_written_only_when_on() {
        let files = Shelf::default();
        files.save_config(&Saved::default().value()).unwrap();
        assert!(!files.saved().contains("context_editing"));
        files.configure(r#"{"context_editing":true}"#);
        let saved = Saved::load(&files, &files).unwrap();
        assert!(saved.context_editing);
        files.save_config(&saved.value()).unwrap();
        assert!(files.saved().contains(r#""context_editing":true"#));
        assert_eq!(saved.section("context_editing"), None);
    }

    #[test]
    fn a_section_this_code_does_not_know_survives_a_save_and_can_be_replaced() {
        let files = Shelf::default();
        files.configure(
            r#"{"model":"lines:m1","lsp":{"java":{"command":"jdtls","extensions":[".java"]}}}"#,
        );
        let mut saved = Saved::load(&files, &files).unwrap();
        files.save_config(&saved.value()).unwrap();
        assert!(
            files.saved().contains(r#""lsp":{"java""#),
            "{}",
            files.saved()
        );
        let declined = json::parse(r#"["java"]"#).unwrap();
        saved.set_section("lsp_declined", Some(declined)).unwrap();
        saved.set_section("lsp", None).unwrap();
        files.save_config(&saved.value()).unwrap();
        let again = Saved::load(&files, &files).unwrap();
        assert_eq!(again.section("lsp"), None);
        assert_eq!(
            again.section("lsp_declined").map(json::Value::to_json),
            Some(r#"["java"]"#.to_string())
        );
        assert!(saved.set_section("model", None).is_err());
    }

    #[test]
    fn settings_start_from_the_provider_defaults_and_the_file_overrides_them() {
        let files = Shelf::default();
        files.configure(r#"{"settings":{"lines":{"api":"http://local"}}}"#);
        let saved = Saved::load(&files, &files).unwrap();
        let schema = [
            Setting {
                key: "api",
                default: "https://api",
            },
            Setting {
                key: "beta",
                default: "on",
            },
        ];
        let settings = saved.settings("lines", &schema);
        assert_eq!(
            (settings.get("api"), settings.get("beta")),
            ("http://local", "on")
        );
        assert_eq!(saved.settings("other", &schema).get("api"), "https://api");
    }

    #[test]
    fn a_broken_hook_says_where_to_fix_it() {
        let files = Shelf::default();
        files.configure(r#"{"hooks":[{"on":"never","command":"x"}]}"#);
        let refused = Saved::load(&files, &files).unwrap_err();
        assert!(refused.contains("hooks in the configuration"), "{refused}");
    }
}
