use super::startup::checkouts;
use builtin::project::settings::{self, Layer, Layers};
use builtin::store::Trusted;
use builtin::tools::connector;
use builtin::tools::environment::Passed;
use harness::Host;
use json::Value;
use sdk::ports::Files;
use sdk::ports::Store;
use std::env;
use std::path::Path;

pub struct Settled {
    pub layers: Vec<(Layer, bool)>,
    pub problems: Vec<String>,
}

pub struct Decided {
    pub active: Vec<Layer>,
    pub notes: Vec<String>,
}

pub fn folders(files: &dyn Files, root: &str) -> Vec<String> {
    let root = files.real(root);
    let others = checkouts(files, &root)
        .into_iter()
        .filter(|each| *each != root);
    std::iter::once(root.clone()).chain(others).collect()
}

pub fn settled(files: &dyn Files, home: &str, root: &str) -> Settled {
    let Layers { found, problems } = settings::layers(files, &folders(files, root));
    let trusted = Trusted {
        files,
        home: home.to_string(),
    };
    let layers = found.into_iter().map(|layer| {
        let holds = trusted.holds(&layer);
        (layer, holds)
    });
    Settled {
        layers: layers.collect(),
        problems,
    }
}

impl Settled {
    pub fn trusted(&self) -> Vec<&Layer> {
        let held = self.layers.iter().filter(|(_, holds)| *holds);
        held.map(|(layer, _)| layer).collect()
    }

    pub fn withheld(&self) -> Vec<String> {
        let waiting = self.layers.iter().filter(|(_, holds)| !*holds);
        let connectors = waiting.flat_map(|(layer, _)| {
            let listed = layer.value.get("connectors").and_then(Value::as_array);
            listed.unwrap_or_default().to_vec()
        });
        connectors
            .flat_map(|entry| connector::variables(&entry))
            .collect()
    }

    pub fn decide(
        self,
        files: &dyn Files,
        home: &str,
        ask: &mut dyn FnMut(&Layer, bool) -> bool,
    ) -> Decided {
        let trusted = Trusted {
            files,
            home: home.to_string(),
        };
        let mut decided = Decided {
            active: Vec::new(),
            notes: self.problems,
        };
        for (layer, holds) in self.layers {
            if holds {
                decided.active.push(layer);
                continue;
            }
            let folder = layer.folder.clone();
            if !ask(&layer, trusted.knows(&folder)) {
                decided.notes.push(format!(
                    "the settings of {folder}/.beta are not in use until you trust them; you are asked again when the program starts"
                ));
                continue;
            }
            if let Err(error) = trusted.keep(&layer) {
                decided.notes.push(error);
            }
            if layer.value.get("environment").is_some() {
                decided.notes.push(format!(
                    "the environment of {folder}/.beta reaches commands from the next start"
                ));
            }
            decided.active.push(layer);
        }
        decided
    }
}

impl Decided {
    pub fn config(&self, user: &Value) -> Value {
        let active: Vec<&Layer> = self.active.iter().collect();
        settings::layered(user, &active)
    }

    pub fn hooks(&self) -> Value {
        let only = self.config(&Value::Null);
        only.get("hooks")
            .cloned()
            .unwrap_or(Value::Array(Vec::new()))
    }
}

pub fn environment(
    config: &Value,
    variables: Vec<(String, String)>,
    also: &[String],
) -> Result<Passed, String> {
    let mut withheld = commands::views::connectors::secrets();
    withheld.extend(also.iter().map(String::as_str));
    builtin::tools::environment::passed(config, &withheld, variables)
}

pub struct Prepared {
    pub root: String,
    pub user: Value,
    pub settled: Settled,
    pub passed: Passed,
}

pub fn prepare(store: &dyn Store, home: &str) -> Result<Prepared, String> {
    local::private_folder(Path::new(home))?;
    let root = env::current_dir()
        .map_err(|error| format!("the current folder is not readable: {error}"))?;
    let root = root.to_string_lossy().into_owned();
    let user = store.config()?.unwrap_or(Value::Null);
    let settled = settled(&local::files::Files, home, &root);
    let known = settings::layered(&user, &settled.trusted());
    let passed = environment(&known, variables(), &settled.withheld())?;
    Ok(Prepared {
        root,
        user,
        settled,
        passed,
    })
}

pub fn decided(
    settled: Settled,
    host: &Host,
    screen: &dyn commands::Console,
    asking: bool,
) -> Decided {
    settled.decide(host.files, &host.home, &mut |layer, changed| {
        asking && commands::views::trust::ask(screen, layer, changed).unwrap_or(false)
    })
}

fn variables() -> Vec<(String, String)> {
    let all = env::vars_os();
    let text =
        all.filter_map(|(name, value)| Some((name.into_string().ok()?, value.into_string().ok()?)));
    text.collect()
}

#[cfg(test)]
mod tests {
    use super::{folders, settled};
    use json::Value;
    use sdk::ports::Files;
    use testkit::Memory;

    const TEAM: &str = r#"{"connectors":[{"name":"jira","url":"https://jira.team","token":"JIRA_TOKEN"}],
        "hooks":[{"on":"stop","command":"./check.sh"}],"environment":["JAVA_HOME"]}"#;

    fn workspace() -> Memory {
        let files = Memory::default();
        for (path, text) in [
            ("/w/.git/HEAD", ""),
            ("/w/.beta/settings.json", TEAM),
            ("/w/api/.git", "gitdir: ../.git/modules/api"),
            (
                "/w/api/.beta/settings.json",
                r#"{"hooks":[{"on":"stop","command":"mvn verify"}]}"#,
            ),
            (
                "/w/notes/.beta/settings.json",
                r#"{"hooks":[{"on":"stop","command":"no"}]}"#,
            ),
        ] {
            files.write(path, text).unwrap();
        }
        files
    }

    #[test]
    fn the_workspace_comes_first_and_only_its_repositories_follow() {
        let files = workspace();
        assert_eq!(folders(&files, "/w"), ["/w", "/w/api"]);
    }

    #[test]
    fn a_layer_is_used_only_once_trusted_and_asked_again_when_it_changes() {
        let files = workspace();
        let first = settled(&files, "/home", "/w");
        assert!(first.trusted().is_empty());
        assert_eq!(first.withheld(), ["JIRA_TOKEN"]);
        let mut asked = Vec::new();
        let decided = first.decide(&files, "/home", &mut |layer, changed| {
            asked.push((layer.folder.clone(), changed));
            layer.folder == "/w"
        });
        assert_eq!(
            asked,
            [("/w".to_string(), false), ("/w/api".to_string(), false)]
        );
        assert_eq!(decided.active.len(), 1);
        assert!(
            decided
                .notes
                .iter()
                .any(|note| note.contains("/w/api/.beta are not in use"))
        );
        assert!(
            decided
                .notes
                .iter()
                .any(|note| note.contains("from the next start"))
        );
        let hooks = decided.hooks();
        let first = hooks.as_array().and_then(|listed| listed.first());
        assert_eq!(
            first
                .and_then(|hook| hook.get("folder"))
                .and_then(Value::as_str),
            Some("/w")
        );
        let config = decided.config(&json::parse(r#"{"model":"mine"}"#).unwrap());
        assert!(config.get("connectors").is_some() && config.get("model").is_some());

        let again = settled(&files, "/home", "/w");
        assert_eq!(again.trusted().len(), 1);
        assert!(again.withheld().is_empty());
        files
            .write("/w/.beta/settings.json", r#"{"environment":["X"]}"#)
            .unwrap();
        let changed = settled(&files, "/home", "/w");
        let mut asked = Vec::new();
        changed.decide(&files, "/home", &mut |layer, changed| {
            asked.push((layer.folder.clone(), changed));
            false
        });
        assert_eq!(
            asked,
            [("/w".to_string(), true), ("/w/api".to_string(), false)]
        );
    }
}
