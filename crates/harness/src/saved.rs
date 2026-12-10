use crate::codec::{config_from, config_json, object, string, text};
use crate::hooks::{self, Hook};
use json::Value;
use sdk::ports::Files;
use sdk::{Config, Setting, Settings};

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Saved {
    pub model: String,
    pub effort: String,
    pub style: String,
    pub small_model: String,
    pub large_model: String,
    pub advisor: bool,
    pub insights: bool,
    pub unsuggested: bool,
    pub providers: Vec<(String, Config)>,
    pub hooks: Vec<Hook>,
    settings: Option<Value>,
    raw_hooks: Option<Value>,
    connectors: Option<Value>,
}

fn providers(value: &Value) -> Vec<(String, Config)> {
    let listed = value
        .get("providers")
        .and_then(Value::as_object)
        .unwrap_or_default();
    listed
        .iter()
        .map(|(id, config)| (id.clone(), config_from(config)))
        .collect()
}

impl Saved {
    pub fn load(files: &dyn Files, path: &str) -> Result<Saved, String> {
        if !files.exists(path) {
            return Ok(Saved::default());
        }
        let value = json::parse(&files.read(path)?)
            .map_err(|error| format!("{path} is not valid JSON ({error}); fix or delete it"))?;
        let raw_hooks = value.get("hooks").cloned();
        Ok(Saved {
            model: text(&value, "model").to_string(),
            effort: text(&value, "effort").to_string(),
            style: text(&value, "style").to_string(),
            small_model: text(&value, "small_model").to_string(),
            large_model: text(&value, "large_model").to_string(),
            advisor: matches!(value.get("advisor"), Some(Value::Bool(true))),
            insights: matches!(value.get("insights"), Some(Value::Bool(true))),
            unsuggested: matches!(value.get("suggest"), Some(Value::Bool(false))),
            providers: providers(&value),
            hooks: hooks::parse(raw_hooks.as_ref()).map_err(|error| format!("{path}: {error}"))?,
            settings: value.get("settings").cloned(),
            raw_hooks,
            connectors: value.get("connectors").cloned(),
        })
    }

    pub fn save(&self, files: &dyn Files, path: &str) -> Result<(), String> {
        let providers = self.providers.iter();
        let providers = providers.map(|(id, config)| (id.clone(), config_json(config)));
        let value = object(vec![
            ("model", string(&self.model)),
            ("effort", string(&self.effort)),
            ("style", string(&self.style)),
            ("small_model", string(&self.small_model)),
            ("large_model", string(&self.large_model)),
            ("advisor", Value::Bool(self.advisor)),
            ("insights", Value::Bool(self.insights)),
            ("suggest", Value::Bool(!self.unsuggested)),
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
        ]);
        files.write(path, &value.to_json())
    }

    pub fn config(&self, provider: &str) -> Option<&Config> {
        let found = self.providers.iter().find(|(id, _)| id == provider);
        found.map(|(_, config)| config)
    }

    pub fn connect(&mut self, provider: &str, config: Config) {
        self.disconnect(provider);
        self.providers.push((provider.to_string(), config));
    }

    pub fn disconnect(&mut self, provider: &str) {
        self.providers.retain(|(id, _)| id != provider);
    }

    pub fn connectors(&self) -> &[Value] {
        let listed = self.connectors.as_ref().and_then(Value::as_array);
        listed.unwrap_or_default()
    }

    pub fn set_connectors(&mut self, connectors: Vec<Value>) {
        self.connectors = Some(Value::Array(connectors));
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
    use sdk::ports::Files;
    use sdk::{Config, Setting};
    use testkit::Memory;

    const PATH: &str = "/home/config.json";

    #[test]
    fn a_missing_file_is_an_empty_configuration() {
        assert_eq!(Saved::load(&Memory::default(), PATH), Ok(Saved::default()));
    }

    #[test]
    fn what_is_saved_is_what_loads_including_parts_this_code_does_not_edit() {
        let files = Memory::default();
        let text = r#"{"model":"lines:m1","effort":"high","providers":{},
            "settings":{"lines":{"api":"http://local"}},
            "hooks":[{"on":"stop","command":"make check"}],
            "connectors":[{"name":"jira","url":"https://jira.test","token":"JIRA_TOKEN"}]}"#;
        files.write(PATH, text).unwrap();
        let mut saved = Saved::load(&files, PATH).unwrap();
        saved.connect(
            "lines",
            Config {
                api_key: "k".to_string(),
                ..Config::default()
            },
        );
        saved.save(&files, PATH).unwrap();
        let again = Saved::load(&files, PATH).unwrap();
        assert_eq!(again, saved);
        assert_eq!(again.hooks.len(), 1);
        assert!(files.read(PATH).unwrap().contains("JIRA_TOKEN"));
        assert_eq!(again.connectors().len(), 1);
        saved.set_connectors(Vec::new());
        saved.save(&files, PATH).unwrap();
        assert!(Saved::load(&files, PATH).unwrap().connectors().is_empty());
        assert_eq!(
            again.config("lines").map(|config| config.api_key.as_str()),
            Some("k")
        );
    }

    #[test]
    fn settings_start_from_the_provider_defaults_and_the_file_overrides_them() {
        let files = Memory::default();
        files
            .write(PATH, r#"{"settings":{"lines":{"api":"http://local"}}}"#)
            .unwrap();
        let saved = Saved::load(&files, PATH).unwrap();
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
    fn a_broken_file_or_hook_says_which_file_to_fix() {
        let files = Memory::default();
        files.write(PATH, "{oops").unwrap();
        assert!(Saved::load(&files, PATH).unwrap_err().contains(PATH));
        files
            .write(PATH, r#"{"hooks":[{"on":"never","command":"x"}]}"#)
            .unwrap();
        assert!(Saved::load(&files, PATH).unwrap_err().contains(PATH));
    }
}
