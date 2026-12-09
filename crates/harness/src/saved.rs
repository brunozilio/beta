use crate::codec::{config_from, config_json, object, string, text};
use crate::hooks::{self, Hook};
use crate::project::{Given, Project};
use json::Value;
use sdk::ports::Files;
use sdk::{Config, Setting, Settings};

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Saved {
    model: String,
    effort: String,
    pub providers: Vec<(String, Config)>,
    pub hooks: Vec<Hook>,
    settings: Option<Value>,
    raw_hooks: Option<Value>,
    trusted: Vec<(String, String)>,
    project: Vec<Given>,
    over_model: String,
    over_effort: String,
}

fn first<'a>(over: &'a str, own: &'a str) -> &'a str {
    if over.is_empty() { own } else { over }
}

fn trusted(value: &Value) -> Vec<(String, String)> {
    let listed = value.get("trusted").and_then(Value::as_object);
    let pair = |(root, text): &(String, Value)| Some((root.clone(), text.as_str()?.to_string()));
    listed.unwrap_or_default().iter().filter_map(pair).collect()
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
            providers: providers(&value),
            hooks: hooks::parse(raw_hooks.as_ref()).map_err(|error| format!("{path}: {error}"))?,
            settings: value.get("settings").cloned(),
            raw_hooks,
            trusted: trusted(&value),
            ..Saved::default()
        })
    }

    pub fn save(&self, files: &dyn Files, path: &str) -> Result<(), String> {
        let providers = self.providers.iter();
        let providers = providers.map(|(id, config)| (id.clone(), config_json(config)));
        let trusted = self.trusted.iter();
        let trusted = trusted.map(|(root, text)| (root.clone(), string(text)));
        let value = object(vec![
            ("model", string(&self.model)),
            ("effort", string(&self.effort)),
            ("providers", Value::Object(providers.collect())),
            (
                "settings",
                self.settings.clone().unwrap_or(Value::Object(Vec::new())),
            ),
            (
                "hooks",
                self.raw_hooks.clone().unwrap_or(Value::Array(Vec::new())),
            ),
            ("trusted", Value::Object(trusted.collect())),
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
        for given in self
            .project
            .iter()
            .filter(|given| given.provider == provider)
        {
            settings = settings.with(&given.key, &given.value);
        }
        settings
    }

    pub fn trusts(&self, root: &str, project: &Project) -> bool {
        let known = self.trusted.iter().find(|(known, _)| known == root);
        known.is_some_and(|(_, text)| *text == project.text)
    }

    pub fn trust(&mut self, root: &str, project: &Project) {
        self.trusted.retain(|(known, _)| known != root);
        self.trusted.push((root.to_string(), project.text.clone()));
    }

    pub fn apply(&mut self, project: Project) {
        self.over_model = project.model;
        self.over_effort = project.effort;
        self.hooks.extend(project.hooks);
        self.project = project.settings;
    }

    pub fn model(&self) -> &str {
        first(&self.over_model, &self.model)
    }

    pub fn effort(&self) -> &str {
        first(&self.over_effort, &self.effort)
    }

    pub fn set_model(&mut self, model: &str) {
        self.over_model.clear();
        self.model = model.to_string();
    }

    pub fn set_effort(&mut self, effort: &str) {
        self.over_effort.clear();
        self.effort = effort.to_string();
    }
}

#[cfg(test)]
mod tests {
    use super::Saved;
    use crate::project::Project;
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
            "hooks":[{"on":"stop","command":"make check"}]}"#;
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
                description: "",
            },
            Setting {
                key: "beta",
                default: "on",
                description: "",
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
    fn a_project_file_overrides_the_saved_settings_and_is_never_written_home() {
        let files = Memory::default();
        files
            .write(PATH, r#"{"settings":{"lines":{"api":"http://local"}}}"#)
            .unwrap();
        files
            .write(
                "/work/config.toml",
                "model = \"lines:m2\"\n\n[providers.lines]\napi = \"http://project\"\n",
            )
            .unwrap();
        let project = Project::load(&files, "/work/config.toml").unwrap().unwrap();
        let mut saved = Saved::load(&files, PATH).unwrap();
        assert!(!saved.trusts("/work", &project));
        saved.trust("/work", &project);
        assert!(saved.trusts("/work", &project) && !saved.trusts("/other", &project));
        saved.apply(project);
        let schema = [Setting {
            key: "api",
            default: "https://api",
            description: "",
        }];
        assert_eq!(
            saved.settings("lines", &schema).get("api"),
            "http://project"
        );
        assert_eq!(saved.model(), "lines:m2");
        saved.save(&files, PATH).unwrap();
        let again = Saved::load(&files, PATH).unwrap();
        assert_eq!(again.settings("lines", &schema).get("api"), "http://local");
        assert_eq!(again.model(), "");
        saved.set_model("lines:m3");
        assert_eq!(saved.model(), "lines:m3");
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
